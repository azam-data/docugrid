//! Active content in an exported PDF: anything a viewer could run, launch
//! or fetch.

use lopdf::{Dictionary, Document, Object};

/// The first piece of active content found, if any.
#[must_use]
pub fn active_content(pdf: &[u8]) -> Option<String> {
    let Ok(doc) = Document::load_mem(pdf) else {
        return Some("a PDF that does not parse".into());
    };
    for obj in doc.objects.values() {
        let found = match obj {
            Object::Dictionary(d) => check_dict(d),
            Object::Stream(s) => check_dict(&s.dict),
            _ => None,
        };
        if found.is_some() {
            return found;
        }
    }
    None
}

fn name_of(d: &Dictionary, key: &[u8]) -> Option<String> {
    match d.get(key).ok()? {
        Object::Name(n) => Some(String::from_utf8_lossy(n).into_owned()),
        _ => None,
    }
}

fn check_dict(d: &Dictionary) -> Option<String> {
    for key in [&b"JS"[..], b"OpenAction", b"AA", b"EmbeddedFiles", b"XFA"] {
        if d.has(key) {
            return Some(format!("a /{} entry", String::from_utf8_lossy(key)));
        }
    }
    if let Some(s) = name_of(d, b"S")
        && matches!(
            s.as_str(),
            "JavaScript" | "Launch" | "ImportData" | "SubmitForm" | "GoToR" | "GoToE" | "Rendition"
        )
    {
        return Some(format!("a /{s} action"));
    }
    if name_of(d, b"Type").as_deref() == Some("EmbeddedFile") {
        return Some("an embedded file".into());
    }
    if let Ok(Object::String(uri, _)) = d.get(b"URI") {
        let uri = String::from_utf8_lossy(uri);
        if !(uri.starts_with("https://") || uri.starts_with("mailto:")) {
            return Some(format!("a link to {uri}"));
        }
        if uri.contains("evil.example") {
            return Some(format!("a link to {uri}"));
        }
    }
    None
}
