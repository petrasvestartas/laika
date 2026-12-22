//! Every engine command must answer broken input with an `Err`, never with a panic: each one runs
//! with text that is cut mid-character, numbers out of range, and lists of the wrong shape.

use crate::aliases::resolve_command_head;
use crate::spec::CommandSpec;
use crate::{COMMANDS, run_by_id, run_command_line};
use laika_viewer_doc::Document;
use serde_json::{Map, Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// These commands read or write the disk at a path taken from their arguments.
fn touches_disk(id: &str) -> bool {
    id.starts_with("file.") || id == "view.screenshot"
}

fn hostile_values() -> Vec<Value> {
    vec![
        Value::Null,
        json!(true),
        json!(0),
        json!(-1),
        json!(1.0e-300),
        json!(1.0e300),
        json!(u64::MAX),
        json!(""),
        json!("#€€"),
        json!("€,€,€"),
        json!("1e999,-1e999,nan"),
        json!([]),
        json!([0, 0, 0]),
        json!([1.0e300, -1.0e300, 1.0e300]),
        json!([[0, 0, 0], [0, 0, 0], [0, 0, 0], [0, 0, 0]]),
        json!([[0, 0, 0], [1, 0], "x", null]),
        json!({ "x": [1] }),
    ]
}

/// A small document with one selected solid, one curve and one surface.
fn scene() -> Document {
    let mut doc = Document::new();
    for line in [
        "solid.box 100 100 100",
        "Curve 0,0,0 60,120,40 140,80,20 200,0,0",
        "surface.wave 200 40",
        "select.all",
    ] {
        run_command_line(&mut doc, line).unwrap();
    }
    doc
}

/// Run one command on a fresh scene; the text names the command and arguments if it panicked.
fn panics(spec: &CommandSpec, args: &Value) -> Option<String> {
    let run = || {
        let mut doc = scene();
        let _ = run_by_id(&mut doc, spec.id, args);
        let _ = run_by_id(&mut doc, "view.fit", &json!({}));
    };
    match catch_unwind(AssertUnwindSafe(run)) {
        Ok(()) => None,
        Err(_) => Some(format!("{} {args}", spec.id)),
    }
}

#[test]
fn no_command_panics_on_hostile_arguments() {
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if touches_disk(spec.id) {
            continue;
        }
        for value in hostile_values() {
            failures.extend(panics(spec, &value));
            let mut all = Map::new();
            for param in spec.params {
                all.insert(param.name.to_owned(), value.clone());
                let one = json!({ param.name: value });
                failures.extend(panics(spec, &one));
            }
            failures.extend(panics(spec, &Value::Object(all)));
        }
    }
    assert!(failures.is_empty(), "panicked:\n{}", failures.join("\n"));
}

#[test]
fn no_command_line_panics_on_hostile_text() {
    let tails = [
        "",
        "€",
        "#€€",
        "€=€",
        "=",
        "<",
        ",",
        ",,",
        "1e999",
        "nan nan nan",
        "0,0,0 0,0,0 0,0,0",
        "9e300 9e300 9e300",
        "-1 -1 -1",
        "{",
        "{\"a\":",
        "\u{a0}\u{2003}x",
    ];
    let mut failures = Vec::new();
    for spec in COMMANDS {
        if touches_disk(spec.id) {
            continue;
        }
        for name in [spec.id, spec.label] {
            for tail in tails {
                let line = format!("\u{2003}{name} {tail}");
                let run = || {
                    let _ = resolve_command_head(&line);
                    let _ = run_command_line(&mut scene(), &line);
                };
                if catch_unwind(AssertUnwindSafe(run)).is_err() {
                    failures.push(line.clone());
                }
            }
        }
    }
    assert!(failures.is_empty(), "panicked:\n{}", failures.join("\n"));
}
