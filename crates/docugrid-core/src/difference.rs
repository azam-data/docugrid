//! How two versions of a thing differ, in words: `typography body size pt:
//! 10 → 11`. Any part of the file that can be written as JSON is compared
//! field by field, so a field to come needs nothing here.

use serde_json::Value;

/// Letters of a value that are shown.
const VALUE_CHARS: usize = 40;
/// Plain values of a list that are shown.
const LIST_ITEMS: usize = 5;

/// The start of `text` in one line.
pub(crate) fn short(text: &str, most: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(most) {
        None => line,
        Some((end, _)) => format!("{}…", line[..end].trim_end()),
    }
}

/// `items` in a sentence, `most` of them: `a, b and c`, `a, b and 7 more`.
pub(crate) fn listed(items: &[String], most: usize) -> String {
    let more = items.len().saturating_sub(most);
    let shown = &items[..items.len() - more];
    match (shown, more) {
        ([], _) => String::new(),
        ([one], 0) => one.clone(),
        ([all @ .., last], 0) => format!("{} and {last}", all.join(", ")),
        (all, more) => format!("{} and {more} more", all.join(", ")),
    }
}

/// A plain value as people write it.
fn shown(value: &Value) -> String {
    match value {
        Value::Null => "not set".into(),
        Value::Bool(true) => "on".into(),
        Value::Bool(false) => "off".into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => format!("\"{}\"", short(s, VALUE_CHARS)),
        Value::Array(all) if all.iter().all(|v| !v.is_object() && !v.is_array()) => {
            if all.is_empty() {
                return "none".into();
            }
            let all: Vec<String> = all.iter().map(shown).collect();
            listed(&all, LIST_ITEMS)
        }
        Value::Array(all) if all.len() == 1 => "1 entry".into(),
        Value::Array(all) => format!("{} entries", all.len()),
        Value::Object(_) => "set".into(),
    }
}

/// What tells an entry of a list from the others, and what to call it.
fn entry(value: &Value) -> Option<(&str, String)> {
    let text = |name: &str| value.get(name).and_then(Value::as_str);
    let id = text("id").or_else(|| text("name"))?;
    let names = ["name", "display_name", "title", "text"];
    let name = names.iter().find_map(|n| text(n)).unwrap_or(id);
    Some((id, format!("\"{}\"", short(name, VALUE_CHARS))))
}

/// The entries of a list that each have an ID or a name.
fn entries(value: &Value) -> Option<Vec<(&str, String, &Value)>> {
    match value {
        Value::Null => Some(Vec::new()),
        Value::Array(all) => {
            let named = all.iter().map(|v| entry(v).map(|(id, name)| (id, name, v)));
            named.collect()
        }
        _ => None,
    }
}

fn joined(path: &str, name: &str) -> String {
    let name = name.replace('_', " ");
    if path.is_empty() {
        name
    } else {
        format!("{path} {name}")
    }
}

fn walk(path: &str, old: &Value, new: &Value, out: &mut Vec<String>) {
    if old == new {
        return;
    }
    let empty = serde_json::Map::new();
    let fields = |v: &Value| v.is_object() || v.is_null();
    if fields(old) && fields(new) {
        let (old, new) = (
            old.as_object().unwrap_or(&empty),
            new.as_object().unwrap_or(&empty),
        );
        let gone = old.keys().filter(|k| !new.contains_key(*k));
        for key in new.keys().chain(gone) {
            let of =
                |map: &serde_json::Map<String, Value>| map.get(key).cloned().unwrap_or(Value::Null);
            walk(&joined(path, key), &of(old), &of(new), out);
        }
        return;
    }
    if (old.is_array() || new.is_array())
        && let (Some(before), Some(after)) = (entries(old), entries(new))
        && !(before.is_empty() && after.is_empty())
    {
        let lead = if path.is_empty() {
            String::new()
        } else {
            format!("{path}: ")
        };
        let count = out.len();
        for (id, name, value) in &after {
            match before.iter().find(|b| b.0 == *id) {
                None => out.push(format!("{lead}add {name}")),
                Some((_, _, was)) => walk(&format!("{lead}{name}"), was, value, out),
            }
        }
        let gone = before.iter().filter(|b| !after.iter().any(|a| a.0 == b.0));
        out.extend(gone.map(|(_, name, _)| format!("{lead}take out {name}")));
        if out.len() == count {
            out.push(format!("{lead}another order"));
        }
        return;
    }
    // As many as before, with nothing to tell them apart: by their place.
    if let (Value::Array(before), Value::Array(after)) = (old, new)
        && before.len() == after.len()
        && before.iter().chain(after).all(Value::is_object)
    {
        for (i, (was, is)) in before.iter().zip(after).enumerate() {
            let place = match after.len() {
                1 => path.to_owned(),
                _ => format!("{path} {}", i + 1),
            };
            walk(&place, was, is, out);
        }
        return;
    }
    // A switch that is off is often left out.
    let shown = |value: &Value, other: &Value| match (value, other) {
        (Value::Null, Value::Bool(true)) => "off".to_owned(),
        _ => shown(value),
    };
    out.push(format!("{path}: {} → {}", shown(old, new), shown(new, old)));
}

/// What `new` has otherwise than `old`, each as `field: before → after`.
pub(crate) fn differences(old: &Value, new: &Value) -> Vec<String> {
    let mut out = Vec::new();
    walk("", old, new, &mut out);
    out
}

/// The same for anything that can be written as JSON.
pub(crate) fn apart<T: serde::Serialize>(old: &T, new: &T) -> Vec<String> {
    let json = |v: &T| serde_json::to_value(v).unwrap_or(Value::Null);
    differences(&json(old), &json(new))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn fields_are_told_by_their_path() {
        let old = json!({"type": {"body_size_pt": 10, "bold": false}, "same": 1, "tag": "a"});
        let new = json!({"type": {"body_size_pt": 11, "bold": true}, "same": 1, "wide": true});
        assert_eq!(
            differences(&old, &new),
            [
                "type body size pt: 10 → 11",
                "type bold: off → on",
                "wide: off → on",
                "tag: \"a\" → not set"
            ]
        );
    }

    #[test]
    fn entries_are_told_by_their_name() {
        let old = json!({"sources": [{"id": "a", "name": "Loans", "rows": 1}, {"id": "b"}]});
        let new = json!({"sources": [{"id": "a", "name": "Loans", "rows": 2}, {"id": "c"}]});
        assert_eq!(
            differences(&old, &new),
            [
                "sources: \"Loans\" rows: 1 → 2",
                "sources: add \"c\"",
                "sources: take out \"b\""
            ]
        );
        let turned = json!([{"id": "b"}, {"id": "a"}]);
        assert_eq!(
            differences(&json!([{"id": "a"}, {"id": "b"}]), &turned),
            ["another order"]
        );
    }

    #[test]
    fn entries_with_no_name_are_told_by_their_place() {
        let page = |w: i32| json!({"frames": [{"id": "f", "rect": {"w": w}}]});
        assert_eq!(
            differences(
                &json!({"pages": [page(1), page(1)]}),
                &json!({"pages": [page(1), page(2)]})
            ),
            ["pages 2 frames: \"f\" rect w: 1 → 2"]
        );
        assert_eq!(
            differences(&json!({"pages": [page(1)]}), &json!({"pages": [page(2)]})),
            ["pages frames: \"f\" rect w: 1 → 2"]
        );
    }

    #[test]
    fn long_lists_are_cut() {
        let all: Vec<String> = ["a", "b", "c"].map(str::to_owned).to_vec();
        assert_eq!(listed(&all, 3), "a, b and c");
        assert_eq!(listed(&all, 2), "a, b and 1 more");
        assert_eq!(listed(&all[..1], 2), "a");
    }
}
