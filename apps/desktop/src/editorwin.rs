//! Pop-out editor windows (part 4b-7c), the rules half: kept free of Tauri
//! types so they are unit-testable on every platform.
//!
//! The SQL editor and the Steps Editor can each open in a window of their
//! own, to put on a second monitor. Such a window loads the same bundled
//! page under the same CSP and guards as the main window. It may send only
//! the data requests its editor needs; anything else is refused before it
//! reaches the app core.

use docugrid_core::ipc::EditorWindow;

/// Window label of an editor (also listed in `capabilities/main.json`).
pub fn label(editor: EditorWindow) -> &'static str {
    match editor {
        EditorWindow::Sql => "editor-sql",
        EditorWindow::Steps => "editor-steps",
    }
}

/// Window title of an editor.
pub fn title(editor: EditorWindow) -> &'static str {
    match editor {
        EditorWindow::Sql => "DocuGrid · SQL Editor",
        EditorWindow::Steps => "DocuGrid · Steps Editor",
    }
}

/// `true` for a pop-out editor window's label.
pub fn is_editor(label: &str) -> bool {
    label.starts_with("editor-")
}

/// Requests a pop-out editor window may send.
const EDITOR_COMMANDS: [&str; 14] = [
    "data_state",
    "data_preview",
    "data_sql_tables",
    "data_sql_functions",
    "data_sql_run",
    "data_sql_undo",
    "data_sql_log",
    "data_sql_clear_log",
    "data_sql_history",
    "data_sql_clear_history",
    "find_in_text",
    "data_steps_text",
    "data_set_steps_text",
    "data_tidy_steps_text",
];

/// `true` when a window labelled `label` may send `cmd`.
pub fn allowed(label: &str, cmd: &str) -> bool {
    !is_editor(label) || EDITOR_COMMANDS.contains(&cmd)
}

/// The script run in a window when another one changed the file's sources,
/// views or SQL records: the main window reloads its Data panel and title
/// bar, an editor window the names it lists and suggests. A fixed text:
/// nothing from the request or the answer is put in it.
pub fn refresh_script(label: &str) -> &'static str {
    if is_editor(label) {
        "globalThis.__dgDataChanged && globalThis.__dgDataChanged();"
    } else {
        "globalThis.__dgRefresh && globalThis.__dgRefresh();"
    }
}

/// A view ID as the app core makes them (letters, digits, `_` and `-`).
pub fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// The script that tells the page it is an editor window, run before the
/// page's own code. Only a known editor name and a checked view ID go in.
pub fn init_script(editor: EditorWindow, pipeline: Option<&str>) -> Option<String> {
    let kind = match editor {
        EditorWindow::Sql => "sql",
        EditorWindow::Steps => "steps",
    };
    let pipeline = match (editor, pipeline) {
        (EditorWindow::Steps, Some(p)) if plain_id(p) => format!("\"{p}\""),
        (EditorWindow::Steps, _) => return None,
        (EditorWindow::Sql, _) => "null".to_owned(),
    };
    Some(format!(
        "globalThis.__DG_EDITOR__ = Object.freeze({{ kind: \"{kind}\", pipeline: {pipeline} }});"
    ))
}

/// The `cmd` of a JSON request, if it has one.
pub fn command_of(request: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(request).ok()?;
    value.get("cmd")?.as_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_windows_send_only_editor_requests() {
        assert!(allowed("main", "save_document"));
        assert!(allowed("editor-sql", "data_sql_run"));
        assert!(allowed("editor-steps", "data_set_steps_text"));
        assert!(allowed("editor-sql", "data_sql_history"));
        for cmd in [
            "save_document",
            "open_document",
            "open_editor_window",
            "data_add_file",
            "export_pdf",
            "",
        ] {
            assert!(!allowed("editor-sql", cmd), "{cmd}");
        }
    }

    #[test]
    fn the_init_script_holds_only_checked_text() {
        assert_eq!(
            init_script(EditorWindow::Sql, Some("x\"; alert(1)")).as_deref(),
            Some("globalThis.__DG_EDITOR__ = Object.freeze({ kind: \"sql\", pipeline: null });")
        );
        assert!(init_script(EditorWindow::Steps, Some("p_sales_1")).is_some());
        assert!(init_script(EditorWindow::Steps, Some("p\"); x(\"")).is_none());
        assert!(init_script(EditorWindow::Steps, Some("")).is_none());
        assert!(init_script(EditorWindow::Steps, None).is_none());
        assert!(init_script(EditorWindow::Steps, Some(&"a".repeat(65))).is_none());
    }

    #[test]
    fn labels_match_the_capability() {
        let cap: serde_json::Value =
            serde_json::from_str(include_str!("../capabilities/main.json")).expect("json");
        for e in [EditorWindow::Sql, EditorWindow::Steps] {
            assert!(is_editor(label(e)));
            assert!(
                cap["windows"]
                    .as_array()
                    .expect("windows")
                    .contains(&serde_json::json!(label(e)))
            );
        }
        assert_eq!(
            command_of(r#"{"cmd":"data_state"}"#).as_deref(),
            Some("data_state")
        );
        assert_eq!(command_of("not json"), None);
    }
}
