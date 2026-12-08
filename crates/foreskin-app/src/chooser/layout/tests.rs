//! `ChooserLayoutTests`. The WinForms control tests are checked against the pure layout.

use super::*;

#[test]
fn group_icon_size_matches_design_ratio_at_full_cell() {
    assert_eq!(group_icon_size_for_cell(40, 64, 24), 64);
}

#[test]
fn group_icon_size_scales_down_with_cell() {
    assert_eq!(group_icon_size_for_cell(20, 64, 24), 32);
}

#[test]
fn group_icon_size_clamps_to_minimum() {
    assert_eq!(group_icon_size_for_cell(10, 64, 24), 24);
}

#[test]
fn group_icon_size_does_not_exceed_design_group() {
    assert_eq!(group_icon_size_for_cell(100, 64, 24), 64);
}

#[test]
fn footer_button_height_matches_design_ratio_at_full_cell() {
    assert_eq!(footer_button_height_for_cell(40, 38, 22), 38);
}

#[test]
fn footer_button_height_scales_down_with_cell() {
    assert_eq!(footer_button_height_for_cell(30, 38, 22), 28);
}

#[test]
fn footer_button_height_clamps_to_minimum() {
    assert_eq!(footer_button_height_for_cell(10, 38, 22), 22);
}

#[test]
fn footer_button_height_does_not_exceed_design_height() {
    assert_eq!(footer_button_height_for_cell(100, 38, 22), 38);
}

fn close(a: f32, b: f32) {
    assert!((a - b).abs() <= 0.01, "{a} != {b}");
}

#[test]
fn footer_font_matches_design_ratio_at_full_cell() {
    close(footer_button_font_size_for_cell(40, 40, 8.25, 6.0), 8.25);
}

#[test]
fn footer_font_scales_down_with_cell() {
    close(footer_button_font_size_for_cell(30, 40, 8.25, 6.0), 6.1875);
}

#[test]
fn footer_font_clamps_to_minimum() {
    close(footer_button_font_size_for_cell(10, 40, 8.25, 6.0), 6.0);
}

#[test]
fn the_grid_reserves_exactly_the_scrollbar_beside_the_cells() {
    let grid = IconGrid::fit(8 * 40, 10 * 40 + SCROLLBAR, 40, 18, SCROLLBAR, 0);
    assert_eq!(grid.width() - grid.cell * COLUMNS, SCROLLBAR);
}

#[test]
fn the_grid_is_sized_to_the_cell_count() {
    let grid = IconGrid::fit(8 * 40, 10 * 40 + SCROLLBAR, 40, 18, SCROLLBAR, 0);
    assert_eq!(grid.cell, 40);
    assert_eq!(grid.height(), 40 * VISIBLE_ROWS);
    assert_eq!(grid.width(), 40 * COLUMNS + SCROLLBAR);
}

#[test]
fn the_grid_rounds_up_to_the_minimum_outer_width() {
    let width = IconGrid::fit(8 * 40, 270, 40, 18, SCROLLBAR, 251).width();
    assert!((251..=270).contains(&width), "{width}");
}

#[test]
fn the_grid_shrinks_when_the_height_is_limited() {
    let grid = IconGrid::fit(8 * 20, 500, 40, 18, SCROLLBAR, 0);
    assert_eq!(grid.cell, 20);
    assert_eq!(grid.height(), 20 * VISIBLE_ROWS);
    assert_eq!(grid.width(), 20 * COLUMNS + SCROLLBAR);
}

/// An item chooser of a game with a handful of groups.
fn item_chooser() -> Contents {
    Contents {
        header: vec![vec![44, 127], vec![130, 100], vec![60, 146]],
        header_extra: 0,
        groups: 8,
        grid: true,
        footer_rows: 0,
        footer_width: 0,
    }
}

fn check_fits(contents: &Contents, width: i32, height: i32) -> Fit {
    let fit = contents.fit(width, height);
    assert!(fit.height <= height - 2 * MARGIN, "{width}x{height}: {fit:?}");
    assert!(fit.width <= width - 2 * MARGIN, "{width}x{height}: {fit:?}");
    let (x, y) = chooser_top_left((20, 20), (fit.width, fit.height), (width, height));
    assert!(x >= MARGIN && y >= MARGIN);
    assert!(x + fit.width <= width - MARGIN && y + fit.height <= height - MARGIN);
    fit
}

#[test]
fn the_item_chooser_fits_a_short_viewer() {
    for (width, height) in [(1280, 720), (1024, 600), (900, 550), (800, 500)] {
        check_fits(&item_chooser(), width, height);
    }
}

#[test]
fn no_dead_space_beside_the_content_when_the_viewer_shrinks() {
    let sizes = [
        (1200, 800),
        (700, 700),
        (500, 500),
        (400, 400),
        (320, 350),
        (280, 300),
        (240, 280),
    ];
    for (width, height) in sizes {
        let contents = item_chooser();
        let fit = contents.fit(width, height);
        assert!(fit.width <= width - 2 * MARGIN);
        // The panel is as wide as its widest part: the grid or the longest header row.
        let widest = fit.grid.map_or(0, IconGrid::width).max(230);
        assert_eq!(fit.width, widest.min(width - 2 * MARGIN), "{width}x{height}: {fit:?}");
    }
}

#[test]
fn the_panel_opens_up_and_left_of_the_anchor_inside_the_viewer() {
    assert_eq!(chooser_top_left((200, 150), (100, 100), (800, 600)), (176, 134));
    assert_eq!(chooser_top_left((0, 0), (100, 100), (800, 600)), (25, 25));
    assert_eq!(chooser_top_left((790, 590), (100, 100), (800, 600)), (675, 475));
}
