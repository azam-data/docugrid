//! DocuGrid desktop shell (Phase 0 skeleton).
//!
//! The frontend runs in WebView2 under a zero-network Content-Security-Policy
//! (see `tauri.conf.json`). This module adds the run-time half of blueprint
//! invariant 4: every navigation away from the bundled UI, every pop-up, every
//! download and every browser permission request is refused.

pub mod policy;

use serde::Serialize;
use tauri::webview::{NewWindowResponse, PermissionResponse};
use tauri::{Manager, WebviewWindowBuilder};

/// Basic build facts shown in the shell's status area.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    name: &'static str,
    version: &'static str,
    build_phase: &'static str,
}

/// The only IPC command in Phase 0. It takes no input and returns no paths.
#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "DocuGrid",
        version: env!("CARGO_PKG_VERSION"),
        build_phase: "Phase 0: Foundation & Multilingual Spike",
    }
}

/// Starts the application.
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![app_info])
        .setup(|app| {
            let config = app
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == "main")
                .cloned()
                .ok_or("main window missing from tauri.conf.json")?;
            WebviewWindowBuilder::from_config(app.handle(), &config)?
                .on_navigation(|url| policy::is_app_url(url.scheme(), url.host_str(), url.port()))
                .on_new_window(|_, _| NewWindowResponse::Deny)
                .on_download(|_, _| false)
                .on_permission_request(|_, _| PermissionResponse::Deny)
                .build()?;
            // Nothing else may create windows; make that explicit.
            debug_assert_eq!(app.webview_windows().len(), 1);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running DocuGrid");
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
    fn capability_grants_only_app_info() {
        let cap: serde_json::Value = serde_json::from_str(CAPABILITY).expect("valid JSON");
        assert_eq!(cap["permissions"], serde_json::json!(["allow-app-info"]));
    }

    #[test]
    fn frontend_has_no_remote_or_inline_code() {
        for (name, text) in UI_FILES {
            let lower = text.to_ascii_lowercase();
            for banned in [
                "http://",
                "https://",
                "//cdn",
                "@import",
                "url(",
                "javascript:",
                "eval(",
                "new function(",
                "innerhtml",
                "document.write",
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
    }
}
