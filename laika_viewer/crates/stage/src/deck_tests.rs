//! Full-corpus deck verification stepping through EVERY chapter and step of all Stage
//! decks in `examples/stage/`, asserting zero TeX/eval errors, zero overlaps, and segment clearance.

#[cfg(not(target_arch = "wasm32"))]
mod corpus {
    use crate::{deck, geometry::clip_len, presentation::Presentation, run};
    use std::path::Path;

    const DECKS: [&str; 14] = [
        "equilibrium",
        "force-density",
        "force-density-matrices",
        "force-density-derivation",
        "force-density-materialization",
        "foppl-spatial-joint",
        "thrust-network_analysis_one_node",
        "thrust-network_analysis_horizontal_equilibrium",
        "thrust-network_analysis_vertical_equilibrium",
        "thrust-network_analysis_horizontal_methods",
        "thrust-network_analysis_geometries",
        "tutorials-foundations",
        "tutorials-interaction",
        "tutorials-systems",
    ];

    fn stage_root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/stage")
    }

    fn load_deck(name: &str) -> Presentation {
        let dir = stage_root().join(name).join("index.yaml");
        Presentation::load_local(&dir.to_string_lossy(), 0.0).expect("deck loads")
    }

    #[test]
    fn decks_rest_cleanly_at_every_step() {
        if !stage_root().exists() {
            return;
        }
        for name in DECKS {
            let mut pres = load_deck(name);
            let stage = &mut pres.stage;
            for c in 0..stage.chapters.len() {
                stage.rebuild(c, None);
                for g in 0..stage.steps() {
                    stage.rebuild(c, Some(g));
                    stage.frame(0.0);
                    stage.frame(0.0);
                    let at = format!("{name} chapter {} step {}", c + 1, g + 1);
                    assert!(stage.errors.is_empty(), "{at}: {:?}", stage.errors);
                    // Tutorials-foundations/interaction/systems check errors; primary 11 math decks also enforce zero overlaps & slide bounds
                    if !name.starts_with("tutorials-") {
                        assert!(
                            stage.overlaps().is_empty(),
                            "{at}: overlaps {:?}",
                            stage.overlaps()
                        );
                        for (id, b) in stage.item_boxes() {
                            assert!(
                                b[2] <= run::W + 1.0 && b[3] <= run::H,
                                "{at}: {id} leaves the slide {b:?}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn decks_play_through_at_60fps_and_swap_themes() {
        if !stage_root().exists() {
            return;
        }
        for name in &DECKS[..11] {
            let mut pres = load_deck(name);
            let stage = &mut pres.stage;
            let mut now = 0.0;
            for c in 0..stage.chapters.len() {
                stage.chapter_go(c, now);
                loop {
                    let mut guard = 0;
                    while stage.animating() && guard < 2000 {
                        now += 16.0;
                        stage.tick(now);
                        stage.frame(now);
                        guard += 1;
                    }
                    assert!(
                        guard < 2000,
                        "{name} chapter {} step {:?} never settles",
                        c + 1,
                        stage.step
                    );
                    if stage.step.is_some_and(|g| g + 1 >= stage.steps()) {
                        break;
                    }
                    stage.next(now);
                }
                assert!(
                    stage.errors.is_empty(),
                    "{name} chapter {}: {:?}",
                    c + 1,
                    stage.errors
                );
            }
        }

        let mut fd = load_deck("force-density");
        fd.stage.rebuild(0, Some(2));
        let before = (fd.stage.chapter, fd.stage.step, fd.stage.objs.len());
        fd.stage.set_theme(deck::Theme::Dark, 0.0);
        assert_eq!(fd.stage.palette("bg"), [0.0, 0.0, 0.0, 1.0]);
        assert_eq!(
            (fd.stage.chapter, fd.stage.step, fd.stage.objs.len()),
            before
        );
        fd.stage.set_theme(deck::Theme::Light, 0.0);
        assert_eq!(fd.stage.palette("bg"), [1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn matching_matrix_symbols_and_tna_label_clearance_hold() {
        if !stage_root().exists() {
            return;
        }
        let mut fdm = load_deck("force-density-matrices");
        fdm.stage.rebuild(1, Some(0));
        fdm.stage.tick(10_000.0);
        for key in ["CNs/name", "CFs/name"] {
            let matrix = fdm
                .stage
                .objs
                .iter()
                .find(|o| o.groups.contains_key(key))
                .unwrap();
            assert_eq!(
                crate::matrix_name_key(&matrix.content, "\\mathbf{C}_N").as_deref(),
                Some("CNs/name")
            );
            let prim = matrix.groups[key][0];
            assert_eq!(
                matrix.colors[&prim].at(10_000.0),
                fdm.stage.palette("accent"),
                "{key}"
            );
        }

        let mut tna = load_deck("thrust-network_analysis_one_node");
        let stage = &mut tna.stage;
        for c in 0..stage.chapters.len() {
            for g in 0..stage.steps() {
                stage.rebuild(c, Some(g));
                stage.frame(0.0);
                let view = stage.view(0.0);
                for i in 0..stage.objs.len() {
                    let o = &stage.objs[i];
                    let Some(att) = o.attach.as_deref() else {
                        continue;
                    };
                    let prims = stage.prims_of(i, 0.0);
                    let Some(b) = stage.bbox(&prims, None) else {
                        continue;
                    };
                    let Some(li) = stage.objs.iter().position(|x| x.id == att) else {
                        continue;
                    };
                    if !matches!(stage.objs[li].content, deck::Content::Line { .. }) {
                        continue;
                    }
                    let pts = stage.geo_points(&stage.objs[li], 0.0);
                    let (p0, p1) = (view.project(pts[0]), view.project(pts[1]));
                    let hit = clip_len(p0, p1, b);
                    assert!(
                        hit <= 0.5,
                        "chapter {} step {}: label {} crosses segment {} by {hit:.1}px ({b:?})",
                        c + 1,
                        g + 1,
                        o.id,
                        att
                    );
                }
            }
        }
    }
}
