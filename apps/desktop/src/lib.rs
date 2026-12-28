//! DocuGrid desktop shell.
//!
//! The frontend runs in WebView2 under a zero-network Content-Security-Policy
//! (see `tauri.conf.json`). This module adds the run-time half of blueprint
//! invariant 4: every navigation away from the bundled UI, every pop-up, every
//! download and every browser permission request is refused. The UI talks to
//! Rust through exactly two commands: `app_info` and `ipc`, a typed JSON
//! request/response contract (`docugrid_core::ipc`) whose answers never carry
//! a folder path.
//!
//! Besides the main window, the SQL editor and the Steps Editor can each open
//! in a window of their own (`editorwin`), built here with the same guards.

mod editorwin;
mod host;
pub mod policy;
mod printer;
mod viewkey;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use docugrid_core::ipc::{EditorWindow, Request, Response};
use docugrid_core::{Session, SessionConfig, Step};
use serde::Serialize;
use tauri::webview::{NewWindowResponse, PermissionResponse};
use tauri::{AppHandle, Manager, Runtime, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use host::DesktopHost;

/// Basic build facts shown in the shell's status area.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    build_phase: &'static str,
}

/// Takes no input and returns no paths.
#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "DocuGrid",
        version: env!("CARGO_PKG_VERSION"),
        build_phase: "Phase 4: Desktop UI",
    }
}

/// The open document, shared by IPC calls.
struct Core(Arc<Mutex<Session<DesktopHost>>>);

/// The typed IPC entry point. `request` is one JSON object from
/// `docugrid_core::ipc::Request`; the answer is one `Response`. Long jobs
/// (preview, export) run after the session is released, so the UI stays
/// responsive to other requests.
///
/// A pop-out editor window may send only its editor's data requests. When
/// one window changes data, the others are told to read it again.
#[tauri::command]
async fn ipc(
    app: AppHandle,
    window: WebviewWindow,
    core: tauri::State<'_, Core>,
    request: String,
) -> Result<String, String> {
    let label = window.label().to_owned();
    let cmd = editorwin::command_of(&request).unwrap_or_default();
    let response = if !editorwin::allowed(&label, &cmd) {
        Response::error("An editor window can't do that.")
    } else if cmd == "close_window" {
        // Only the main window, after the person agreed in its own dialog.
        if label == "main" {
            CLOSE_CONFIRMED.store(true, Ordering::SeqCst);
            if let Some(main) = app.get_webview_window("main") {
                let _ = main.close();
            }
            Response::Ok
        } else {
            Response::error("An editor window can't do that.")
        }
    } else if cmd == "open_editor_window" {
        match serde_json::from_str::<Request>(&request) {
            Ok(Request::OpenEditorWindow { editor, pipeline }) => {
                match open_editor(&app, editor, pipeline.as_deref()) {
                    Ok(()) => Response::Ok,
                    Err(message) => Response::error(message),
                }
            }
            _ => Response::error("That request is not one DocuGrid knows."),
        }
    } else {
        let session = Arc::clone(&core.0);
        let (response, data_changed) = tauri::async_runtime::spawn_blocking(move || {
            let Ok(mut s) = session.lock() else {
                let stopped = Response::error("DocuGrid stopped after an internal error");
                return (stopped, false);
            };
            let before = s.data_revision();
            let step = s.handle_json(&request);
            let data_changed = s.data_revision() != before;
            drop(s);
            match step {
                Step::Reply(r) => (r, data_changed),
                Step::Later(job) => (job(), data_changed),
            }
        })
        .await
        .unwrap_or_else(|_| (Response::error("the request did not finish"), false));
        if data_changed {
            refresh_others(&app, &label);
        }
        response
    };
    if label == "main" && matches!(response, Response::Document { .. }) {
        // Another document is open: its data is not what the editors show.
        close_editors(&app);
    }
    serde_json::to_string(&response).map_err(|e| e.to_string())
}

/// Set once the person agreed to close with unsaved changes.
static CLOSE_CONFIRMED: AtomicBool = AtomicBool::new(false);

/// The script run in the main window when it is closed with unsaved
/// changes. A fixed text: nothing from the document is put in it.
const ASK_CLOSE: &str = "globalThis.__dgAskClose && globalThis.__dgAskClose();";

/// Whether the open document has unsaved changes. A session that can't be
/// read (busy or stopped) counts as saved, so the window can always close.
fn unsaved<R: Runtime>(app: &AppHandle<R>) -> bool {
    let Some(core) = app.try_state::<Core>() else {
        return false;
    };
    core.0.try_lock().is_ok_and(|session| session.is_dirty())
}

/// Has every window but the one labelled `from`, which made the change, read
/// the data again.
fn refresh_others<R: Runtime>(app: &AppHandle<R>, from: &str) {
    for (label, window) in app.webview_windows() {
        if label != from {
            let _ = window.eval(editorwin::refresh_script(&label));
        }
    }
}

/// Closes every pop-out editor window.
fn close_editors<R: Runtime>(app: &AppHandle<R>) {
    for (label, window) in app.webview_windows() {
        if editorwin::is_editor(&label) {
            let _ = window.destroy();
        }
    }
}

/// Opens (or brings forward) an editor in a window of its own. With a second
/// monitor the window opens there, maximised; otherwise it opens centred.
fn open_editor<R: Runtime>(
    app: &AppHandle<R>,
    editor: EditorWindow,
    pipeline: Option<&str>,
) -> Result<(), String> {
    let label = editorwin::label(editor);
    let script =
        editorwin::init_script(editor, pipeline).ok_or("Pick a view in the Data panel first.")?;
    if let Some(open) = app.get_webview_window(label) {
        if let (EditorWindow::Steps, Some(p)) = (editor, pipeline) {
            // `p` passed `plain_id` inside `init_script` above.
            let _ = open.eval(format!(
                "globalThis.__dgOpenSteps && globalThis.__dgOpenSteps(\"{p}\");"
            ));
        }
        let _ = open.unminimize();
        let _ = open.set_focus();
        return Ok(());
    }
    let main = app.get_webview_window("main");
    let here = main
        .as_ref()
        .and_then(|w| w.current_monitor().ok().flatten());
    let other = here.and_then(|h| {
        app.available_monitors()
            .ok()?
            .into_iter()
            .find(|m| m.position() != h.position())
    });
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title(editorwin::title(editor))
        .initialization_script(&script)
        .min_inner_size(640.0, 420.0)
        .visible(false)
        .devtools(false)
        .on_navigation(|url| policy::is_app_url(url.scheme(), url.host_str(), url.port()))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_download(|_, _| false)
        .on_permission_request(|_, _| PermissionResponse::Deny)
        .incognito(true);
    let builder = if other.is_some() {
        builder
    } else {
        builder.inner_size(1100.0, 680.0).center()
    };
    let window = builder
        .build()
        .map_err(|_| "DocuGrid could not open the editor window.")?;
    if let Some(m) = other {
        let at = m.position();
        let _ = window.set_position(tauri::PhysicalPosition::new(at.x + 40, at.y + 40));
        let _ = window.maximize();
    }
    let _ = window.show();
    let _ = window.set_focus();
    Ok(())
}

/// Removes `WEBVIEW2_*` variables (they can add browser arguments such as a
/// remote-debugging port, or point at another browser build).
fn strip_webview_overrides() {
    let names: Vec<std::ffi::OsString> = std::env::vars_os()
        .map(|(k, _)| k)
        .filter(|k| {
            k.to_str()
                .is_some_and(|k| k.to_ascii_uppercase().starts_with("WEBVIEW2_"))
        })
        .collect();
    for name in names {
        #[allow(unsafe_code)]
        // SAFETY: called first thing in `run`, before Tauri or anything else
        // has started another thread, so nothing reads the environment
        // concurrently.
        unsafe {
            std::env::remove_var(name);
        }
    }
}

/// Starts the application.
pub fn run() {
    strip_webview_overrides();
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info, ipc])
        .on_window_event(|window, event| {
            // The editor windows belong to the main one: they close with it.
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                close_editors(window.app_handle());
                // Busy or stopped: any recovery copy stays, to be offered.
                if let Some(core) = window.app_handle().try_state::<Core>()
                    && let Ok(mut session) = core.0.try_lock()
                {
                    session.closing();
                }
            }
            // Unsaved changes: the page asks first, and sends close_window
            // only when the person says the changes may go.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.label() == "main"
                && !CLOSE_CONFIRMED.load(Ordering::SeqCst)
                && unsaved(window.app_handle())
                && let Some(main) = window.app_handle().get_webview_window("main")
            {
                api.prevent_close();
                let _ = main.eval(ASK_CLOSE);
            }
        })
        .setup(|app| {
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
                .cloned()
                .ok_or("main window missing from tauri.conf.json")?;
            let window = WebviewWindowBuilder::from_config(app.handle(), &config)?
                .on_navigation(|url| policy::is_app_url(url.scheme(), url.host_str(), url.port()))
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_download(|_, _| false)
                .on_permission_request(|_, _| PermissionResponse::Deny)
                // InPrivate: no disk cache, cookies or storage, so document
                // text shown in the editor is not written to WebView2's
                // profile folder.
                .incognito(true)
                .build()?;
            // Only `open_editor` creates other windows, later; make that
            // explicit.
            debug_assert_eq!(app.webview_windows().len(), 1);
            let data_dir = app.path().app_local_data_dir().ok();
            let view_key = data_dir.as_deref().and_then(viewkey::load);
            let config = SessionConfig {
                worker_exe: dgd_dataworker::client::default_worker_path().ok(),
                // Shipped next to docugrid.exe; without it, layout runs in
                // the app and the shield popover says so.
                render_worker_exe: docugrid_renderworker::client::default_worker_path()
                    .ok()
                    .filter(|p| p.exists()),
                layout_in_app: Some(docugrid_core::layout_in_app()),
                view_key,
                font_dirs: pc_font_dirs(),
                recent_list: data_dir.as_ref().map(|dir| dir.join("recent-files.json")),
                recovery_dir: data_dir.as_ref().map(|dir| dir.join("recovery")),
                reviews_dir: data_dir.as_ref().map(|dir| dir.join("signback")),
                dictionaries: docugrid_core::default_dictionaries(),
                templates: docugrid_core::template::library::default_dir(),
                writing_file: data_dir.map(|dir| dir.join("writing.json")),
                ..SessionConfig::default()
            };
            let session = Session::new(DesktopHost::new(window), config)?;
            app.manage(Core(Arc::new(Mutex::new(session))));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running DocuGrid");
}

/// Windows font folders: the system folder and the current user's own
/// (fonts installed "for me only"). Only names and licence flags of the
/// fonts there reach the editor.
fn pc_font_dirs() -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    if let Some(root) = std::env::var_os("SystemRoot").or_else(|| std::env::var_os("windir")) {
        dirs.push(std::path::PathBuf::from(root).join("Fonts"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(
            std::path::PathBuf::from(local)
                .join("Microsoft")
                .join("Windows")
                .join("Fonts"),
        );
    }
    dirs
}

#[cfg(test)]
mod tests {
    use super::policy::REQUIRED_CSP_DIRECTIVES;

    const CONFIG: &str = include_str!("../tauri.conf.json");
    const CAPABILITY: &str = include_str!("../capabilities/main.json");
    const UI_FILES: [(&str, &str); 3] = [
        ("index.html", include_str!("../ui/index.html")),
        ("app.css", include_str!("../ui/app.css")),
        ("app.js", include_str!("../ui/app.js")),
    ];

    /// The PDF's fonts, copied for the editor's page sheets (page view).
    const UI_FONTS: [(&str, &[u8], &[u8]); 6] = [
        (
            "NotoSans-Regular.ttf",
            include_bytes!("../ui/fonts/NotoSans-Regular.ttf"),
            include_bytes!("../../../crates/docugrid-typeset/fonts/NotoSans-Regular.ttf"),
        ),
        (
            "NotoSans-Bold.ttf",
            include_bytes!("../ui/fonts/NotoSans-Bold.ttf"),
            include_bytes!("../../../crates/docugrid-typeset/fonts/NotoSans-Bold.ttf"),
        ),
        (
            "NotoSansBengali-Regular.ttf",
            include_bytes!("../ui/fonts/NotoSansBengali-Regular.ttf"),
            include_bytes!("../../../crates/docugrid-typeset/fonts/NotoSansBengali-Regular.ttf"),
        ),
        (
            "NotoSansBengali-Bold.ttf",
            include_bytes!("../ui/fonts/NotoSansBengali-Bold.ttf"),
            include_bytes!("../../../crates/docugrid-typeset/fonts/NotoSansBengali-Bold.ttf"),
        ),
        (
            "NotoNaskhArabic-Regular.ttf",
            include_bytes!("../ui/fonts/NotoNaskhArabic-Regular.ttf"),
            include_bytes!("../../../crates/docugrid-typeset/fonts/NotoNaskhArabic-Regular.ttf"),
        ),
        (
            "NotoNaskhArabic-Bold.ttf",
            include_bytes!("../ui/fonts/NotoNaskhArabic-Bold.ttf"),
            include_bytes!("../../../crates/docugrid-typeset/fonts/NotoNaskhArabic-Bold.ttf"),
        ),
    ];

    #[test]
    fn editor_fonts_are_the_pdf_fonts() {
        // The editor's sheets must use the very files Typst embeds, or the
        // page view would not match the PDF.
        let css = UI_FILES[1].1;
        for (name, ui, typeset) in UI_FONTS {
            assert!(ui == typeset, "ui/fonts/{name} differs from the PDF's copy");
            assert!(
                css.contains(&format!("url(\"fonts/{name}\")")),
                "app.css does not load {name}"
            );
        }
    }

    fn config() -> serde_json::Value {
        serde_json::from_str(CONFIG).expect("tauri.conf.json is valid JSON")
    }

    #[test]
    fn csp_contains_every_blueprint_directive() {
        let config = config();
        let csp = config["app"]["security"]["csp"]
            .as_str()
            .expect("csp is a string");
        let directives: Vec<&str> = csp.split(';').map(str::trim).collect();
        for required in REQUIRED_CSP_DIRECTIVES {
            assert!(
                directives.contains(&required),
                "CSP lacks `{required}`: {csp}"
            );
        }
        assert!(
            !csp.contains("http"),
            "CSP must not allow any remote origin: {csp}"
        );
        assert!(
            !csp.contains("unsafe-"),
            "CSP must not use unsafe-* sources: {csp}"
        );
        assert!(!csp.contains('*'), "CSP must not use wildcards: {csp}");
    }

    #[test]
    fn csp_cannot_be_weakened_by_tauri() {
        let config = config();
        let security = &config["app"]["security"];
        assert_eq!(security["dangerousDisableAssetCspModification"], false);
        assert_eq!(security["freezePrototype"], true);
        assert!(
            security.get("devCsp").is_none(),
            "no separate, weaker dev CSP"
        );
        assert!(security.get("pattern").is_none() || security["pattern"]["use"] == "brownfield");
    }

    #[test]
    fn main_window_is_built_in_code_with_guards() {
        let config = config();
        let windows = config["app"]["windows"].as_array().expect("windows array");
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0]["label"], "main");
        assert_eq!(
            windows[0]["create"], false,
            "window must be built by run() so guards apply"
        );
        assert_eq!(windows[0]["devtools"], false);
    }

    #[test]
    fn capability_grants_only_the_two_commands() {
        let cap: serde_json::Value = serde_json::from_str(CAPABILITY).expect("valid JSON");
        assert_eq!(
            cap["permissions"],
            serde_json::json!(["allow-app-info", "allow-ipc"])
        );
    }

    #[test]
    fn frontend_has_no_remote_or_inline_code() {
        // The hand-written page and style sheet: nothing remote, nothing inline.
        // The one `url(` allowed is the style sheet's own fonts, next to it.
        for (name, text) in &UI_FILES[..2] {
            let mut lower = text.to_ascii_lowercase();
            for font in UI_FONTS {
                lower = lower.replace(
                    &format!("url(\"fonts/{}\")", font.0.to_ascii_lowercase()),
                    "",
                );
            }
            for banned in [
                "http://",
                "https://",
                "//cdn",
                "@import",
                "url(",
                "javascript:",
                "expression(",
            ] {
                assert!(!lower.contains(banned), "{name} contains `{banned}`");
            }
        }
        let html = UI_FILES[0].1.to_ascii_lowercase();
        assert!(!html.contains("<style"), "index.html must not inline CSS");
        assert!(
            !html.contains(" style="),
            "index.html must not use style attributes"
        );
        for tag in html.split("<script").skip(1) {
            assert!(
                tag.trim_start().starts_with("src="),
                "index.html must not inline scripts"
            );
        }
        let handler = html
            .split_whitespace()
            .find(|w| w.starts_with("on") && w.contains('='));
        assert!(
            handler.is_none(),
            "inline event handler in index.html: {handler:?}"
        );

        // The bundle (our code plus ProseMirror): no way to load or run
        // anything from elsewhere. ProseMirror's own sources are checked
        // more strictly by frontend/scripts/check-sources.mjs; addresses
        // here appear only in its comments and error messages.
        let js = UI_FILES[2].1.to_ascii_lowercase();
        for banned in [
            "fetch(",
            "xmlhttprequest",
            "websocket",
            "eventsource",
            "sendbeacon",
            "import(",
            "importscripts",
            "eval(",
            "new function(",
            "document.write",
            "javascript:",
            "localstorage",
            "sessionstorage",
            "indexeddb",
            "window.open",
            "serviceworker",
        ] {
            assert!(!js.contains(banned), "app.js contains `{banned}`");
        }
        const DOC_HOSTS: [&str; 4] = [
            "prosemirror.net/",
            "developer.mozilla.org/",
            "w3c.github.io/",
            "www.w3.org/2000/svg",
        ];
        for (i, _) in js.match_indices("://") {
            let rest = &js[i + 3..];
            if rest.starts_with(|c: char| c.is_ascii_alphanumeric()) {
                assert!(
                    DOC_HOSTS.iter().any(|h| rest.starts_with(h)),
                    "app.js mentions an unexpected address: {}",
                    &js[i.saturating_sub(8)..(i + 40).min(js.len())]
                );
            }
        }
    }
}
