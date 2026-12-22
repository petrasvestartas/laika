//! Unit tests for the panel dividers (resize, hide, open) and the three-dot grips (move).

use crate::panel_layout::{COMMAND_ROW_PX, HIDDEN_LAYERS_PX, PanelLayout};
use crate::theme::IconGrid;
use crate::tree_view::Branch;
use crate::workbench::LaikaWorkbench;
use eframe::egui::{self, Event, Modifiers, PointerButton, Pos2, pos2};
use laika_viewer_doc::Document;

const WINDOW: egui::Vec2 = egui::vec2(1200.0, 800.0);

fn frame(app: &mut LaikaWorkbench, ctx: &egui::Context, events: Vec<Event>) {
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, WINDOW)),
        events,
        ..egui::RawInput::default()
    };
    let _ = ctx.run_ui(input, |ui| app.run_panels_and_keys(ui));
}

fn press(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    }
}

/// Move to `from`, press, move to `to` in two steps and release, one event per frame.
fn drag(app: &mut LaikaWorkbench, ctx: &egui::Context, from: Pos2, to: Pos2) {
    let half_way = from + (to - from) * 0.5;
    frame(app, ctx, Vec::new());
    frame(app, ctx, vec![Event::PointerMoved(from)]);
    frame(app, ctx, vec![press(from, true)]);
    frame(app, ctx, vec![Event::PointerMoved(half_way)]);
    frame(app, ctx, vec![Event::PointerMoved(to)]);
    frame(app, ctx, vec![press(to, false)]);
    frame(app, ctx, Vec::new());
}

fn workbench() -> (LaikaWorkbench, egui::Context) {
    let mut app = LaikaWorkbench::headless(Document::new());
    app.execute_line("Layers On").unwrap();
    (app, egui::Context::default())
}

#[test]
fn dragging_the_layers_divider_resizes_hides_and_reopens_the_panel() {
    let (mut app, ctx) = workbench();
    // 1200 / 3 = 400 px wide by default, so the divider starts at x = 800.
    drag(&mut app, &ctx, pos2(801.0, 300.0), pos2(700.0, 300.0));
    assert_eq!(app.ui_state.layout.layers_px(1200.0), 500.0);
    drag(&mut app, &ctx, pos2(701.0, 300.0), pos2(1190.0, 300.0));
    assert!(app.ui_state.layout.layers_hidden);
    let strip = 1200.0 - HIDDEN_LAYERS_PX + 1.0;
    drag(&mut app, &ctx, pos2(strip, 300.0), pos2(900.0, 300.0));
    assert!(!app.ui_state.layout.layers_hidden);
    assert_eq!(app.ui_state.layout.layers_px(1200.0), 300.0);
}

#[test]
fn dragging_the_command_divider_opens_and_closes_the_history() {
    let (mut app, ctx) = workbench();
    let closed = 800.0 - COMMAND_ROW_PX + 1.0;
    drag(&mut app, &ctx, pos2(300.0, closed), pos2(300.0, 500.0));
    assert!(app.ui_state.command_expanded);
    assert_eq!(app.ui_state.layout.command_px(true, 800.0), 300.0);
    drag(&mut app, &ctx, pos2(300.0, 501.0), pos2(300.0, 790.0));
    assert!(!app.ui_state.command_expanded);
}

#[test]
fn dragging_the_grips_moves_the_panels_to_the_opposite_side() {
    let (mut app, ctx) = workbench();
    drag(&mut app, &ctx, pos2(1000.0, 13.0), pos2(100.0, 300.0));
    assert!(app.ui_state.layout.layers_on_left);
    drag(&mut app, &ctx, pos2(11.0, 785.0), pos2(300.0, 50.0));
    assert!(app.ui_state.layout.command_on_top);
    drag(&mut app, &ctx, pos2(11.0, 15.0), pos2(300.0, 700.0));
    assert!(!app.ui_state.layout.command_on_top);
}

#[test]
fn sizes_stay_valid_for_tiny_windows_and_broken_numbers() {
    let layout = PanelLayout {
        layers_width: Some(f32::NAN),
        command_height: Some(f32::INFINITY),
        ..PanelLayout::default()
    };
    for window in [0.0, 50.0, 4000.0] {
        assert!(layout.layers_px(window).is_finite());
        assert!(layout.command_px(true, window).is_finite());
    }
}

#[test]
fn icons_keep_whole_pixels_at_every_screen_scaling() {
    for scaling in [1.0_f32, 1.25, 1.5, 1.75, 2.0, 2.625, 3.0] {
        for row in 0..20 {
            let corner = pos2(1187.3, 8.0 + 20.0 * row as f32);
            let cell = egui::Rect::from_min_size(corner, egui::vec2(20.0, 20.0));
            let grid = IconGrid::new(scaling, cell);
            // Both borders of the horizontal line through the centre lie between two pixels.
            for y in [-0.5, 0.5] {
                let border = grid.at(0.0, y).y * scaling;
                assert!(
                    (border - border.round()).abs() < 0.01,
                    "{scaling}: {border}"
                );
            }
            let width = (grid.at(4.0, 0.0).x - grid.at(-4.0, 0.0).x) * scaling;
            assert!(
                (width - 8.0 * scaling.round()).abs() < 0.01,
                "{scaling}: {width}"
            );
        }
    }
}

#[test]
fn icons_of_the_layer_tree_stand_below_their_column_titles() {
    let (mut app, ctx) = workbench();
    app.execute_line("layer.create").unwrap();
    let last = app.doc.layers.len() - 1;
    assert!(last > 0 && !app.doc.layers[last].locked);
    // Title bar 24 px, column titles 20 px, then rows of 20 px; `Lock` is the middle column.
    let lock = pos2(1135.0, 44.0 + 20.0 * last as f32 + 10.0);
    drag(&mut app, &ctx, lock, lock);
    assert!(app.doc.layers[last].locked);
}

#[test]
fn branch_lines_continue_only_past_rows_with_more_siblings() {
    let first = Branch::default().child(false);
    let leaf = first.child(true);
    assert_eq!(leaf.depth, 2);
    assert!(leaf.continues(1) && !leaf.continues(2));
    let mut deep = Branch::default();
    for _ in 0..100 {
        deep = deep.child(false);
    }
    assert!(!deep.continues(99) && deep.indent_px() < 200.0);
}
