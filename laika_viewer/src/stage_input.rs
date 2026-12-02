//! Stage presentation keyboard/pointer input (`handle_stage_input`), `Stage` prompt command
//! parser (`try_stage_command`), and Command Dock `STAGE_EXTRA_VERBS` chips.

use crate::stage_fetch::set_dom_stage_flag;
use egui::{Key, Sense};
use laika_viewer_stage::Presentation;
use laika_viewer_ui_egui::{ExtraVerb, UiState};

const OPT_STAGE: &[(&str, &str)] = &[
    ("01", "Stage 01"),
    ("fd", "Stage force-density"),
    ("matrices", "Stage force-density-matrices"),
    ("Off", "Stage Off"),
];

pub(crate) const STAGE_EXTRA_VERBS: &[ExtraVerb] = &[("Stage", OPT_STAGE)];

/// Parse and apply `Stage [<deck>] [<chapter>] [<step>] [dark|light|off]` onto `UiState`.
pub(crate) fn try_stage_command(trimmed: &str, state: &mut UiState) -> Option<String> {
    let head = trimmed.get(..5)?;
    if !head.eq_ignore_ascii_case("stage") {
        return None;
    }
    let rest = &trimmed[5..];
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let toks: Vec<&str> = rest.split_whitespace().collect();
    if toks.first().is_some_and(|t| t.eq_ignore_ascii_case("off"))
        || (toks.is_empty() && state.stage_deck.is_some())
    {
        state.stage_deck = None;
        set_dom_stage_flag("0");
        return Some("Stage Off".to_owned());
    }
    let deck = toks.first().copied().unwrap_or("01");
    state.stage_deck = Some(deck.to_owned());
    state.stage_chapter = None;
    state.stage_step = None;
    for &tok in toks.iter().skip(1) {
        if tok.eq_ignore_ascii_case("dark") || tok.eq_ignore_ascii_case("light") {
            state.stage_theme = Some(tok.to_ascii_lowercase());
        } else if let Ok(n) = tok.parse::<usize>() {
            if state.stage_chapter.is_none() {
                state.stage_chapter = Some(n);
            } else {
                state.stage_step = Some(n);
            }
        }
    }
    Some(format!("Stage {deck}"))
}

/// Forward keyboard navigation and 3D/2D split-pane mouse gestures into `Presentation`.
pub(crate) fn handle_stage_input(
    ui: &mut egui::Ui,
    pres: &mut Presentation,
    rect_3d: egui::Rect,
    rect_2d: egui::Rect,
    now_ms: f64,
) {
    let keys: Vec<Key> = ui.input(|i| {
        i.events
            .iter()
            .filter_map(|e| match e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.command && !modifiers.ctrl && !modifiers.alt => Some(*key),
                _ => None,
            })
            .collect()
    });
    for k in keys {
        let _ = pres.on_key(k, now_ms);
    }

    let r3 = ui.interact(
        rect_3d,
        egui::Id::new("stage-3d-pane"),
        Sense::click_and_drag(),
    );
    if r3.double_clicked() {
        pres.stage.user = [0.0, 0.0, 1.0];
        pres.stage.cam_serial += 1;
    } else if r3.dragged() {
        let d = r3.drag_delta();
        pres.stage.user[0] -= f64::from(d.x) * 0.35;
        pres.stage.user[1] = (pres.stage.user[1] + f64::from(d.y) * 0.35).clamp(-85.0, 85.0);
        pres.stage.cam_serial += 1;
    }
    if r3.hovered() {
        let wy: f32 = ui.input(|i| i.smooth_scroll_delta.y);
        if wy.abs() > 0.1 {
            pres.stage.user[2] =
                (pres.stage.user[2] * 1.0018_f64.powf(f64::from(wy))).clamp(0.2, 8.0);
            pres.stage.cam_serial += 1;
        }
    }
    if ui
        .interact(rect_2d, egui::Id::new("stage-2d-pane"), Sense::click())
        .clicked()
    {
        pres.stage.next(now_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stage_command_parses_deck_chapter_step_theme_and_off() {
        let mut s = UiState::default();
        assert_eq!(try_stage_command("Stagecoach", &mut s), None);
        assert_eq!(
            try_stage_command("Stage fd 2 3 Dark", &mut s).as_deref(),
            Some("Stage fd")
        );
        assert_eq!(s.stage_deck.as_deref(), Some("fd"));
        assert_eq!((s.stage_chapter, s.stage_step), (Some(2), Some(3)));
        assert_eq!(s.stage_theme.as_deref(), Some("dark"));
        assert_eq!(
            try_stage_command("stage", &mut s).as_deref(),
            Some("Stage Off")
        );
        assert!(s.stage_deck.is_none());
    }
}
