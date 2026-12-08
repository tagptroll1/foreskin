//! Screen placement of the floating edit panels (`EditPanelScreenLayout` and
//! `FloatingTooltipRenderer.getTooltipScreenBounds`), in viewer coordinates.

pub const DEFAULT_MARGIN: i32 = 25;
/// Length of the arrow between a node and its panel.
pub const ARROW: i32 = 10;
/// Where a locked recipe editor sits, and its distance to the recipe card.
pub const LOCKED_CORNER: i32 = 15;
pub const LOCKED_GAP: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ScreenRect {
    pub const fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }

    pub fn right(self) -> i32 {
        self.x + self.width
    }

    pub fn bottom(self) -> i32 {
        self.y + self.height
    }

    pub fn union(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self::new(
            x,
            y,
            self.right().max(other.right()) - x,
            self.bottom().max(other.bottom()) - y,
        )
    }

    pub fn shifted(self, by: (i32, i32)) -> Self {
        Self::new(self.x + by.0, self.y + by.1, self.width, self.height)
    }
}

pub fn clamp_rect_to_viewer(bounds: ScreenRect, viewer: (i32, i32), margin: i32) -> ScreenRect {
    // Not `clamp`: a panel larger than the viewer stays at the margin.
    let place = |at: i32, length: i32, room: i32| {
        let max = margin.max(room - margin - length);
        if at < margin { margin } else { at.min(max) }
    };
    ScreenRect {
        x: place(bounds.x, bounds.width, viewer.0),
        y: place(bounds.y, bounds.height, viewer.1),
        ..bounds
    }
}

pub fn shift_to_fit(desired: ScreenRect, viewer: (i32, i32), margin: i32) -> (i32, i32) {
    let clamped = clamp_rect_to_viewer(desired, viewer, margin);
    (clamped.x - desired.x, clamped.y - desired.y)
}

pub fn fits_viewer(bounds: ScreenRect, viewer: (i32, i32), margin: i32) -> bool {
    bounds.x >= margin
        && bounds.y >= margin
        && bounds.right() <= viewer.0 - margin
        && bounds.bottom() <= viewer.1 - margin
}

/// Which side of its anchor a panel is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

/// A panel beside `anchor`, centred on it vertically.
pub fn beside(anchor: (i32, i32), size: (i32, i32), side: Side) -> ScreenRect {
    let x = match side {
        Side::Left => anchor.0 - ARROW - size.0 / 2 - size.0 / 2,
        Side::Right => anchor.0 + ARROW + size.0 / 2 - size.0 / 2,
    };
    ScreenRect::new(x, anchor.1 - size.1 / 2, size.0, size.1)
}

/// The flow editor goes left of its node.
pub fn place_flow(left_anchor: (i32, i32), size: (i32, i32), viewer: (i32, i32)) -> ScreenRect {
    let desired = beside(left_anchor, size, Side::Left);
    desired.shifted(shift_to_fit(desired, viewer, DEFAULT_MARGIN))
}

/// The recipe editor goes left of its node and the recipe card right of it, both moved
/// together to fit; locked, they sit in the top left corner.
pub fn place_recipe(
    left_anchor: (i32, i32),
    right_anchor: (i32, i32),
    editor: (i32, i32),
    card: (i32, i32),
    viewer: (i32, i32),
    locked: bool,
) -> (ScreenRect, ScreenRect) {
    if locked {
        let edit = ScreenRect::new(LOCKED_CORNER, LOCKED_CORNER, editor.0, editor.1);
        let card = ScreenRect::new(edit.right() + LOCKED_GAP, edit.y, card.0, card.1);
        return (edit, card);
    }
    let edit = beside(left_anchor, editor, Side::Left);
    let card = beside(right_anchor, card, Side::Right);
    let shift = shift_to_fit(edit.union(card), viewer, DEFAULT_MARGIN);
    (edit.shifted(shift), card.shifted(shift))
}

#[cfg(test)]
mod tests {
    //! `EditPanelScreenLayoutTests`.

    use super::*;

    const VIEWER: (i32, i32) = (1200, 800);
    const MARGIN: i32 = DEFAULT_MARGIN;

    #[test]
    fn clamp_rect_to_viewer_keeps_bounds_inside_viewer() {
        let off_bottom = ScreenRect::new(100, 900, 472, 689);
        let clamped = clamp_rect_to_viewer(off_bottom, VIEWER, MARGIN);

        assert!(fits_viewer(clamped, VIEWER, MARGIN));
        assert_eq!(clamped.width, off_bottom.width);
        assert_eq!(clamped.height, off_bottom.height);
    }

    #[test]
    fn clamp_rect_to_viewer_shifts_up_when_panel_extends_below_viewer() {
        let off_bottom = ScreenRect::new(200, 700, 400, 200);
        let clamped = clamp_rect_to_viewer(off_bottom, VIEWER, MARGIN);

        assert!(clamped.y < off_bottom.y);
        assert_eq!(clamped.y, VIEWER.1 - MARGIN - off_bottom.height);
    }

    #[test]
    fn clamp_rect_to_viewer_shifts_down_when_panel_extends_above_viewer() {
        let off_top = ScreenRect::new(200, -50, 300, 150);
        let clamped = clamp_rect_to_viewer(off_top, VIEWER, MARGIN);

        assert_eq!(clamped.y, MARGIN);
    }

    #[test]
    fn get_shift_to_fit_union_of_two_panels_uses_single_delta_for_both() {
        let left = ScreenRect::new(50, 750, 472, 689);
        let right = ScreenRect::new(left.right() + 5, 750, 300, 400);
        let union = left.union(right);
        let shift = shift_to_fit(union, VIEWER, MARGIN);

        assert!(fits_viewer(union.shifted(shift), VIEWER, MARGIN));
        assert!(shift.1 < 0, "Tall union below the viewer should shift upward.");
    }

    #[test]
    fn fits_viewer_returns_true_for_bounds_already_inside() {
        let inside = ScreenRect::new(MARGIN, MARGIN, 200, 100);
        assert!(fits_viewer(inside, VIEWER, MARGIN));
    }

    #[test]
    fn panels_go_beside_the_node_or_into_the_corner() {
        let (edit, card) = place_recipe((500, 400), (700, 400), (400, 300), (210, 200), VIEWER, false);
        assert_eq!(edit, ScreenRect::new(90, 250, 400, 300));
        assert_eq!(card, ScreenRect::new(710, 300, 210, 200));

        let (edit, card) = place_recipe((500, 400), (700, 400), (400, 300), (210, 200), VIEWER, true);
        assert_eq!((edit.x, edit.y), (15, 15));
        assert_eq!((card.x, card.y), (420, 15));

        assert_eq!(
            place_flow((100, 400), (300, 100), VIEWER),
            ScreenRect::new(25, 350, 300, 100)
        );
    }
}
