//! Command Dock completion matcher (`compact_starts_with`, `completion_choices`,
//! `active_option_chips`, `resolve_submitted_line`) over classic verbs and dotted IDs.

use crate::completion_verbs::{CLASSIC_VERBS, ClassicVerb};
use crate::stage_ext::ExtraVerb;
use laika_viewer_engine::{COMMANDS, find_command};

/// One item in the floating completion popup above the `Command:` prompt.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionItem {
    pub display: String,
    pub insert: String,
    pub run_immediately: bool,
}

/// Zero-allocation ASCII case-insensitive prefix match ignoring whitespace.
pub fn compact_starts_with(haystack: &str, needle: &str) -> bool {
    let mut h = haystack.bytes().filter(|b| !b.is_ascii_whitespace());
    for nb in needle.bytes().filter(|b| !b.is_ascii_whitespace()) {
        let Some(hb) = h.next() else {
            return false;
        };
        if !hb.eq_ignore_ascii_case(&nb) {
            return false;
        }
    }
    true
}

fn find_verb(head: &str) -> Option<&'static ClassicVerb> {
    let h = head.trim();
    CLASSIC_VERBS.iter().find(|c| {
        c.name.eq_ignore_ascii_case(h) || (!c.dotted.is_empty() && c.dotted.eq_ignore_ascii_case(h))
    })
}

fn find_extra<'a>(head: &str, extra: &'a [ExtraVerb]) -> Option<&'a ExtraVerb> {
    let h = head.trim();
    extra.iter().find(|e| e.0.eq_ignore_ascii_case(h))
}

/// Clickable `(label, full_command_line)` option chips (`0` heap allocations).
pub fn active_option_chips(input: &str) -> &'static [(&'static str, &'static str)] {
    active_option_chips_with(input, &[])
}

pub(crate) fn active_option_chips_with(
    input: &str,
    extra: &[ExtraVerb],
) -> &'static [(&'static str, &'static str)] {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return &[];
    }
    let head = trimmed.split_whitespace().next().unwrap_or("");
    if let Some(c) = find_verb(head) {
        return c.options;
    }
    if let Some(e) = find_extra(head, extra) {
        return e.1;
    }
    if !trimmed.contains('.') && !trimmed.contains(char::is_whitespace) {
        if let Some(c) = CLASSIC_VERBS
            .iter()
            .find(|c| compact_starts_with(c.name, trimmed))
        {
            return c.options;
        }
        if let Some(e) = extra.iter().find(|e| compact_starts_with(e.0, trimmed)) {
            return e.1;
        }
    }
    &[]
}

/// Ordered completion candidates matching classic Rhino/Session names and dotted IDs.
pub fn completion_choices(input: &str) -> Vec<CompletionItem> {
    completion_choices_with(input, &[])
}

pub(crate) fn completion_choices_with(input: &str, extra: &[ExtraVerb]) -> Vec<CompletionItem> {
    let ts = input.trim_start();
    if let Some((head, tail)) = ts.split_once(char::is_whitespace) {
        let options = if let Some(verb) = find_verb(head) {
            verb.options
        } else if let Some((_, chips)) = find_extra(head, extra) {
            *chips
        } else {
            &[]
        };
        if !options.is_empty() {
            let pat = tail.trim();
            let mut matches = Vec::new();
            for &(label, line) in options {
                if compact_starts_with(label, pat) {
                    matches.push(CompletionItem {
                        display: line.to_owned(),
                        insert: line.to_owned(),
                        run_immediately: true,
                    });
                }
            }
            if !matches.is_empty() {
                return matches;
            }
        }
    }

    let q = ts.trim();
    let dotted_mode = q.contains('.');
    let mut out = Vec::new();

    if !dotted_mode {
        for c in CLASSIC_VERBS {
            if compact_starts_with(c.name, q) {
                let ins = if c.needs_args {
                    format!("{} ", c.name)
                } else {
                    c.name.to_owned()
                };
                out.push(CompletionItem {
                    display: c.name.to_owned(),
                    insert: ins,
                    run_immediately: !c.needs_args,
                });
            }
        }
        for &(name, _) in extra {
            if compact_starts_with(name, q) {
                out.push(CompletionItem {
                    display: name.to_owned(),
                    insert: name.to_owned(),
                    run_immediately: true,
                });
            }
        }
    }

    if !q.is_empty() {
        let ql = q.to_ascii_lowercase();
        for spec in COMMANDS {
            let short = spec.id.split('.').nth(1).unwrap_or(spec.id);
            let hit = if dotted_mode {
                spec.id.starts_with(&ql) || spec.id.contains(&ql)
            } else {
                short.starts_with(&ql) || spec.id.starts_with(&ql)
            };
            if hit && !out.iter().any(|item| item.display == spec.id) {
                let req = spec.params.iter().any(|p| p.required);
                let ins = if req {
                    format!("{} ", spec.id)
                } else {
                    spec.id.to_owned()
                };
                out.push(CompletionItem {
                    display: spec.id.to_owned(),
                    insert: ins,
                    run_immediately: !req,
                });
            }
        }
    }
    out.truncate(16);
    out
}

/// Resolve a submitted prompt line, completing unambiguous bare prefixes (`"Lay"` -> `"Layers"`).
pub fn resolve_submitted_line(raw: &str) -> String {
    resolve_submitted_line_with(raw, &[])
}

pub(crate) fn resolve_submitted_line_with(raw: &str, extra: &[ExtraVerb]) -> String {
    let t = raw.trim();
    if t.is_empty() || t.contains(char::is_whitespace) {
        return t.to_owned();
    }
    if find_verb(t).is_some()
        || find_extra(t, extra).is_some()
        || find_command(&t.to_ascii_lowercase()).is_some()
    {
        return t.to_owned();
    }
    for choice in completion_choices_with(t, extra) {
        if choice.run_immediately {
            return choice.display;
        }
    }
    t.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_classic_session_names_dotted_ids_and_option_chips() {
        assert!(compact_starts_with("Select All", "selecta"));
        assert!(!compact_starts_with("Box", "Boxy"));
        assert_eq!(completion_choices("Lay")[0].display, "Layers");
        assert_eq!(active_option_chips("Layers").len(), 3);
        assert_eq!(completion_choices("Layers ")[0].display, "Layers On");
        assert!(
            completion_choices("solid.b")
                .iter()
                .any(|c| c.display == "solid.box")
        );
        assert_eq!(resolve_submitted_line("Lay"), "Layers");
    }
}
