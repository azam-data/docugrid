//! Webview security policy, kept free of Tauri types so it is unit-testable on
//! every platform.
//!
//! Blueprint invariant 4 (Zero-Network UI): the WebView2 frontend may only ever
//! show DocuGrid's own bundled pages. It may not navigate anywhere else, open
//! pop-ups, download files or be granted browser permissions (camera,
//! microphone, location, clipboard read, local fonts, file system access…).

/// Origins the bundled frontend is served from. Windows (WebView2) uses
/// `http://tauri.localhost`; Linux/macOS dev builds use `tauri://localhost`.
const APP_ORIGINS: [(&str, &str); 3] = [
    ("http", "tauri.localhost"),
    ("https", "tauri.localhost"),
    ("tauri", "localhost"),
];

/// Returns `true` only for URLs that point at the bundled frontend.
pub fn is_app_url(scheme: &str, host: Option<&str>, port: Option<u16>) -> bool {
    port.is_none()
        && APP_ORIGINS.iter().any(|(s, h)| {
            scheme.eq_ignore_ascii_case(s) && host.is_some_and(|x| x.eq_ignore_ascii_case(h))
        })
}

/// The Content-Security-Policy directives the blueprint requires verbatim.
pub const REQUIRED_CSP_DIRECTIVES: [&str; 4] = [
    "default-src 'self'",
    "connect-src 'none'",
    "script-src 'self'",
    "object-src 'none'",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_bundled_origins_are_navigable() {
        assert!(is_app_url("http", Some("tauri.localhost"), None));
        assert!(is_app_url("tauri", Some("localhost"), None));
        assert!(!is_app_url("https", Some("example.com"), None));
        assert!(!is_app_url("http", Some("tauri.localhost.evil.com"), None));
        assert!(!is_app_url("http", Some("tauri.localhost"), Some(8080)));
        assert!(!is_app_url("file", None, None));
        assert!(!is_app_url("ms-msdt", None, None));
        assert!(!is_app_url("javascript", None, None));
    }
}
