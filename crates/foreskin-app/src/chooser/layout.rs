//! Sizes of the chooser at 96 dpi (`ChooserLayout`, `ChooserIconGrid.ApplyLayout`, the sizing of
//! `IRChooserPanel.Ui`, `EditPanelScreenLayout.GetChooserTopLeft`). egui scales for the display.

pub const COLUMNS: i32 = 10;
pub const VISIBLE_ROWS: i32 = 8;

pub const CELL: i32 = 40;
pub const GROUP_ICON: i32 = 64;
pub const SCROLLBAR: i32 = 17;
pub const FILTER_TEXT_WIDTH: i32 = 127;
pub const QUALITY_COMBO_WIDTH: i32 = 146;
pub const ITEM_ICON: i32 = 40;
pub const MIN_CELL: i32 = 18;
pub const MIN_GROUP_ICON: i32 = 24;
pub const FOOTER_BUTTON_HEIGHT: i32 = 38;
pub const MIN_FOOTER_BUTTON_HEIGHT: i32 = 22;
pub const FOOTER_FONT: f32 = 8.25;
pub const MIN_FOOTER_FONT: f32 = 6.0;
pub const MIN_VISIBLE_ROWS: i32 = 4;
/// Space kept free around the panel.
pub const MARGIN: i32 = 25;
/// Margin around a group button.
pub const GROUP_MARGIN: i32 = 1;
/// A line of the header.
pub const HEADER_LINE: i32 = 24;

pub fn group_icon_size_for_cell(cell: i32, design_group: i32, min_group: i32) -> i32 {
    let from_cell = (cell as f32 * (GROUP_ICON as f32 / CELL as f32)).round_ties_even() as i32;
    design_group.min(min_group.max(from_cell))
}

pub fn footer_button_height_for_cell(cell: i32, design_height: i32, min_height: i32) -> i32 {
    let from_cell = (cell as f32 * (FOOTER_BUTTON_HEIGHT as f32 / CELL as f32)).round_ties_even() as i32;
    min_height.max(design_height.min(from_cell))
}

pub fn footer_button_font_size_for_cell(cell: i32, design_cell: i32, design_size: f32, min_size: f32) -> f32 {
    let from_cell = cell as f32 * (design_size / design_cell as f32);
    min_size.max(design_size.min(from_cell))
}

/// The icon grid: square cells and a scrollbar beside them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconGrid {
    pub cell: i32,
    pub scrollbar: i32,
}

impl IconGrid {
    pub fn width(self) -> i32 {
        self.cell * COLUMNS + self.scrollbar
    }

    pub fn height(self) -> i32 {
        self.cell * VISIBLE_ROWS
    }

    /// Fits the grid into the allotted area, widening it towards `min_outer_width`.
    pub fn fit(
        available_height: i32,
        max_width: i32,
        design_cell: i32,
        min_cell: i32,
        scrollbar: i32,
        min_outer_width: i32,
    ) -> Self {
        let by_height = (available_height / VISIBLE_ROWS).max(1);
        let by_width = ((max_width - scrollbar) / COLUMNS).max(1);
        let mut cell = design_cell.min(by_height.min(by_width));
        cell = if available_height >= min_cell * VISIBLE_ROWS {
            min_cell.max(cell)
        } else {
            cell.max(1)
        };
        if min_outer_width > 0 {
            let wanted = ((min_outer_width - scrollbar) as f64 / f64::from(COLUMNS)).ceil() as i32;
            let wanted = min_cell.max(design_cell.min(wanted));
            if wanted * COLUMNS + scrollbar <= max_width {
                cell = cell.max(wanted.min(by_height));
            }
        }
        Self { cell, scrollbar }
    }
}

/// What the panel has to hold.
#[derive(Debug, Clone, Default)]
pub struct Contents {
    /// The widths of the controls of each header row; a row too narrow for them wraps.
    pub header: Vec<Vec<i32>>,
    /// Extra height of the first header line (the item icon).
    pub header_extra: i32,
    /// Number of group buttons; ignored without a grid.
    pub groups: usize,
    pub grid: bool,
    pub footer_rows: i32,
    /// The width the footer buttons ask for.
    pub footer_width: i32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    pub width: i32,
    pub height: i32,
    pub header_height: i32,
    pub group_size: i32,
    /// Less than the buttons need on very short windows; the group area then scrolls.
    pub groups_height: i32,
    pub grid: Option<IconGrid>,
    pub footer_button_height: i32,
    pub footer_font: f32,
}

/// Lines needed for controls of these widths in a row `width` wide.
fn wrapped_lines(items: &[i32], width: i32) -> i32 {
    let (mut lines, mut used) = (1, 0);
    for &item in items {
        if used > 0 && used + item > width {
            lines += 1;
            used = 0;
        }
        used += item;
    }
    lines
}

/// Rows of group buttons.
fn group_rows(groups: usize, size: i32, width: i32) -> i32 {
    let per_row = (width / (size + 2 * GROUP_MARGIN)).max(1);
    (groups as i32 + per_row - 1) / per_row
}

impl Contents {
    /// The largest panel that fits a viewer of this size: the cells, and with them the group
    /// icons and footer buttons, shrink until it does.
    pub fn fit(&self, viewer_width: i32, viewer_height: i32) -> Fit {
        let max_width = (viewer_width - 2 * MARGIN).max(1);
        let max_height = (viewer_height - 2 * MARGIN).max(1);
        let header_natural = self.header.iter().map(|row| row.iter().sum::<i32>()).max();
        let chrome_width = header_natural.unwrap_or(0).max(self.footer_width);

        let mut cell = CELL;
        loop {
            let fit = self.at_cell(cell, max_width, max_height, chrome_width);
            if fit.height <= max_height || cell <= 1 {
                return fit;
            }
            cell -= 1;
        }
    }

    fn at_cell(&self, cell: i32, max_width: i32, max_height: i32, chrome_width: i32) -> Fit {
        let min_outer = chrome_width.max(MIN_VISIBLE_ROWS * MIN_CELL + SCROLLBAR);
        let grid = self.grid.then(|| {
            let min_outer = min_outer.min(CELL * COLUMNS + SCROLLBAR);
            IconGrid::fit(cell * VISIBLE_ROWS, max_width, CELL, MIN_CELL, SCROLLBAR, min_outer)
        });
        let width = grid.map_or(0, IconGrid::width).max(chrome_width).min(max_width);
        let lines: i32 = self.header.iter().map(|row| wrapped_lines(row, width)).sum();
        let header_height = lines * HEADER_LINE + self.header_extra;

        let used_cell = grid.map_or(CELL, |g| g.cell);
        let footer_button_height =
            footer_button_height_for_cell(used_cell, FOOTER_BUTTON_HEIGHT, MIN_FOOTER_BUTTON_HEIGHT);
        let footer_height = self.footer_rows * footer_button_height;

        let group_size = group_icon_size_for_cell(used_cell, GROUP_ICON, MIN_GROUP_ICON);
        let (groups_height, grid_height) = match grid {
            Some(grid) => {
                let wanted = group_rows(self.groups, group_size, width) * (group_size + 2 * GROUP_MARGIN);
                let room = max_height - header_height - footer_height - MIN_CELL * VISIBLE_ROWS;
                (wanted.min(room.max(MIN_GROUP_ICON)), grid.height())
            }
            None => (0, 0),
        };
        Fit {
            width,
            height: header_height + groups_height + grid_height + footer_height,
            header_height,
            group_size,
            groups_height,
            grid,
            footer_button_height,
            footer_font: footer_button_font_size_for_cell(used_cell, CELL, FOOTER_FONT, MIN_FOOTER_FONT),
        }
    }
}

/// The panel's top left corner: a little up and left of `anchor`, kept inside the viewer.
pub fn chooser_top_left(anchor: (i32, i32), size: (i32, i32), viewer: (i32, i32)) -> (i32, i32) {
    let clamp = |wanted: i32, length: i32, room: i32| {
        let max = MARGIN.max(room - MARGIN - length);
        if wanted < MARGIN { MARGIN } else { wanted.min(max) }
    };
    (
        clamp(anchor.0 - 24, size.0, viewer.0),
        clamp(anchor.1 - 16, size.1, viewer.1),
    )
}

#[cfg(test)]
mod tests;
