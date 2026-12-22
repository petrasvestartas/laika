//! Unit tests for OpenType `MATH` TeX layout, expression evaluation, matrix sign fills,
//! `$hole` block expansion, palettes, label halos, and `Presentation` painting.

use crate::{deck, eval, font, paint, presentation::Presentation, run, tex};
use std::collections::HashMap;
use std::rc::Rc;

fn fonts() -> font::Fonts {
    font::Fonts::embedded().expect("embedded NewCM fonts parse")
}

#[test]
fn fraction_rule_sits_on_the_math_axis() {
    let f = fonts();
    let e = tex::typeset(&f, r"\frac{a}{b}", &HashMap::new(), false);
    let rule = e
        .prims
        .iter()
        .find(|p| matches!(p.shape, tex::Shape::Rect { .. }))
        .expect("a fraction rule");
    let tex::Shape::Rect { h, .. } = rule.shape else {
        panic!("expected rect");
    };
    let centre = -(rule.y + h / 2.0);
    assert!(
        (centre - f.c.axis).abs() < 1e-3,
        "rule centre {centre} vs axis {}",
        f.c.axis
    );
    assert!(e.h > 0.8 && e.d > 0.3);
}

#[test]
fn parts_keep_their_tex_as_key() {
    let f = fonts();
    let e = tex::typeset(
        &f,
        r"{{x_k - x_0}}^2 + {{\mathbf{L}^{-1}\,\mathbf{f}}}",
        &HashMap::new(),
        false,
    );
    assert_eq!(e.part(&tex::normalize_key("x_k - x_0")).len(), 5);
    assert_eq!(
        e.part(&tex::normalize_key(r"\mathbf{L}^{-1}\,\mathbf{f}"))
            .len(),
        4
    );
    assert!(e.unknown.is_empty());
}

#[test]
fn unknown_commands_are_reported_and_text_keeps_spaces() {
    let f = fonts();
    let e = tex::typeset(&f, r"\nosuch{x}", &HashMap::new(), false);
    assert_eq!(e.unknown, vec![r"\nosuch".to_owned()]);
    let one = tex::typeset(&f, r"\text{ab}", &HashMap::new(), false);
    let two = tex::typeset(&f, r"\text{a b}", &HashMap::new(), false);
    assert!(two.w > one.w + 0.2);
}

#[test]
fn nested_tex_and_equation_options_keep_their_content() {
    let src = r#"
slides:
  - title: Load
    steps:
      - say: 'What is the force in the cables?'
        do:
          - tex: {tex: 'f_1 = \ ?\qquad f_2 = \ ?', align: left}
      - say: 'The node equilibrium.'
        eq: {tex: '\mathbf{f}_1 + \mathbf{f}_2 + \mathbf{p} = \mathbf{0}', align: left}
      - say: 'A scalar equation with options.'
        eq: 'x = 1'
        align: left
        color: x
      - say: 'A nested follow-up equation.'
        then: {tex: 'x = 2', align: left}
      - say: 'A scalar follow-up equation.'
        then: 'x = 3'
        align: left
"#;
    let chapter = deck::chapter(src, "nested.yaml").unwrap();
    let expected = [
        r"f_1 = \ ?\qquad f_2 = \ ?",
        r"\mathbf{f}_1 + \mathbf{f}_2 + \mathbf{p} = \mathbf{0}",
        "x = 1",
        "x = 2",
        "x = 3",
    ];
    for (step, expected) in chapter.slides[0].steps.iter().zip(expected) {
        let object = match &step.actions.last().unwrap().kind {
            deck::Kind::Add(objects) => &objects[0],
            deck::Kind::Derive { obj, .. } => obj,
            _ => panic!("the step must write a formula"),
        };
        let deck::Content::Tex(actual) = &object.content else {
            panic!("the step must contain TeX");
        };
        assert_eq!(actual.as_str(), expected);
        assert_eq!(object.align.as_deref(), Some("left"));
    }
    let deck::Kind::Add(objects) = &chapter.slides[0].steps[2].actions[0].kind else {
        panic!("expected add");
    };
    assert_eq!(objects[0].color.as_deref(), Some("x"));
}

#[test]
fn expressions_and_macros_build_cleanly() {
    struct Named;
    impl eval::Points for Named {
        fn point(&self, name: &str) -> Option<[f64; 3]> {
            match name {
                "A" => Some([0.0, 0.0, 0.0]),
                "B" => Some([3.0, 4.0, 0.0]),
                _ => None,
            }
        }
    }
    let value = serde_yaml_ng::Value::String("mid(A, B) + [0, 0, 1]".into());
    let pos = deck::pos(&value, "t").unwrap();
    assert_eq!(eval::position(&pos, &Named).unwrap(), [1.5, 2.0, 1.0]);
    assert_eq!(eval::fill("l = {=len(A,B):.2}", &Named), "l = 5.00");
    // More digits than `format!` allows, and nesting deeper than the call stack.
    assert!(eval::fill("{=1:.99999999}", &Named).starts_with("1.000"));
    for deep in ["(", "-", "[", "abs("] {
        assert!(eval::eval(&deep.repeat(100_000), &Named).is_err());
    }

    let src = "
title: given
net:
  fixed: {n1: [0, 0, 0], n2: [5, 0, 3]}
  free: {n0: [2, 1, 1]}
  cables: {e0: [n0, n1], e1: [n0, n2]}
slides:
  - title: the givens
    steps:
      - show: net
      - fill: xF
      - reveal: C
";
    let ch = deck::chapter(src, "given.yaml").unwrap();
    let idx = deck::index("name: t\nchapters: [given.yaml]").unwrap();
    let mut stage = run::Stage::new(Rc::new(fonts()), idx, vec![ch]);
    for step in 0..3 {
        stage.rebuild(0, Some(step));
        stage.frame(0.0);
        assert!(stage.errors.is_empty(), "step {step}: {:?}", stage.errors);
    }
}

#[test]
fn palettes_matrix_highlights_and_sign_fills_match_specification() {
    let light = deck::theme_palette(deck::Theme::Light);
    let dark = deck::theme_palette(deck::Theme::Dark);
    let mut a: Vec<_> = light.keys().collect();
    let mut b: Vec<_> = dark.keys().collect();
    a.sort();
    b.sort();
    assert_eq!(a, b);
    assert_eq!(light["bg"], [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(dark["bg"], [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(light["pos"], tex::hex("#ff5c9a").unwrap());
    assert_eq!(light["neg"], tex::hex("#4c9bff").unwrap());
    assert_eq!(light["yellow"], tex::hex("#ffc400").unwrap());

    let ch = deck::chapter(
        "slides:\n  - title: m\n    steps:\n      - matrix: {id: M, rows: [[1, -1, 0]], rowlabels: [n_0], collabels: [x, y, z]}\n      - color: {target: 'M[0,0]', color: yellow}\n",
        "c.yaml",
    )
    .unwrap();
    let idx = deck::index("name: Fills\nchapters: [c.yaml]").unwrap();
    let mut stage = run::Stage::new(Rc::new(fonts()), idx, vec![ch]);
    stage.rebuild(0, Some(0));
    let matrix = stage.objs.iter().find(|o| o.id == "M").unwrap();
    let mut fills = Vec::new();
    for prim in &matrix.expr.prims {
        if matches!(prim.shape, tex::Shape::Rect { .. }) {
            fills.push(prim.color);
        }
    }
    assert_eq!(
        fills,
        vec![
            Some(stage.palette("pos")),
            Some(stage.palette("neg")),
            Some(stage.palette("cell")),
        ]
    );
    stage.rebuild(0, Some(1));
    stage.tick(10_000.0);
    let matrix = stage.objs.iter().find(|o| o.id == "M").unwrap();
    let entry = matrix.groups["0,0"][1];
    assert_eq!(matrix.colors[&entry].at(10_000.0), stage.palette("ink"));
}

#[test]
fn presentation_paints_landscape_and_portrait_and_dilates_halos() {
    let (ow, oh, pad, bytes) = paint::dilate_alpha(&[255], 1, 1, 4.5);
    assert_eq!((ow, oh, pad), (13, 13, 6));
    assert_eq!(bytes[6 * ow + 6], 255);
    assert_eq!(bytes[6 * ow + 10], 255);
    assert!(bytes[6 * ow + 11] > 100);
    assert_eq!(bytes[0], 0);

    let index = deck::index("name: Presentation\nchapters: [one.yaml]").unwrap();
    let chapter = deck::chapter(
        "slides: [{title: One, steps: [{say: 'A formula', eq: 'x=1'}]}]",
        "one.yaml",
    )
    .unwrap();
    let mut p = Presentation::new(fonts(), index, vec![chapter], Vec::new(), 125.0);
    p.stage.open_at(1, 1, 125.0);
    p.stage.tick(10_000.0);
    let context = egui::Context::default();
    context.options_mut(|options| options.max_passes = 1.try_into().unwrap());
    for size in [[1280.0, 720.0], [420.0, 840.0]] {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(size[0], size[1]));
        p.stage.changed = true;
        let mut more = false;
        let output = context.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |root| {
                more = p.paint(root.painter(), screen, 2.0);
            },
        );
        assert!(more);
        assert!(!output.shapes.is_empty());
        assert!(p.stage.errors.is_empty(), "{:?}", p.stage.errors);
    }
}

#[test]
fn deeply_nested_tex_is_reported_instead_of_overflowing_the_stack() {
    let f = fonts();
    let nested = [
        "{",
        "{{",
        "x^{",
        r"\sqrt",
        r"\sqrt{",
        r"\left(",
        r"\frac{a}{",
        "x'_a",
    ];
    for piece in nested {
        let e = tex::typeset(&f, &piece.repeat(20_000), &HashMap::new(), false);
        assert!(piece == "x'_a" || e.unknown.contains(&"nested too deeply".to_owned()));
    }
    tex::typeset(
        &f,
        &format!("x{}", "'_a".repeat(20_000)),
        &HashMap::new(),
        false,
    );
}
