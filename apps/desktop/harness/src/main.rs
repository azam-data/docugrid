//! Test-only server for the Playwright end-to-end tests.
//!
//! It serves `apps/desktop/ui` on `127.0.0.1` and answers the UI's one IPC
//! command with the real [`docugrid_core::Session`], so the tests drive the
//! same Rust core as the desktop app. Only the window differs:
//!
//! * a small shim stands in for `window.__TAURI__.core.invoke` and posts
//!   each request to `/ipc` (the only network use the page is allowed);
//! * native file dialogs are scripted by the test through `/__test/*`.
//!
//! The page gets the desktop app's Content Security Policy, with
//! `connect-src 'self'` so the shim can reach `/ipc`.
//!
//! Usage: `docugrid-harness <ui-dir> [port]` (port 0 picks a free one). The
//! first line on stdout is `LISTENING <port>`.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dgd_vault::crypto::KdfParams;
use docugrid_core::ipc::Response;
use docugrid_core::{FileKind, Host, Session, SessionConfig, Step};
use serde_json::{Value, json};

const CSP: &str = "default-src 'self'; connect-src 'self'; img-src 'self' blob:; script-src 'self'; \
                   object-src 'none'; base-uri 'none'; form-action 'none'; frame-src 'none'";

const SHIM: &str = r"// Test shim: the desktop app's IPC bridge, over HTTP to the harness.
window.__TAURI__ = {
  core: {
    invoke(cmd, args) {
      if (cmd === 'app_info') {
        return fetch('/app_info').then((r) => r.json());
      }
      if (cmd !== 'ipc') return Promise.reject(new Error('command not allowed: ' + cmd));
      return fetch('/ipc', { method: 'POST', headers: { 'content-type': 'text/plain' }, body: args.request })
        .then((r) => r.text());
    },
  },
};
";

/// Dialog answers queued by the test, and links the UI asked to open.
#[derive(Debug, Default)]
struct ScriptedHost {
    open: VecDeque<PathBuf>,
    save: VecDeque<PathBuf>,
    asked: Vec<String>,
    links: Vec<String>,
}

impl Host for ScriptedHost {
    fn pick_open(&mut self, kind: FileKind) -> Option<PathBuf> {
        self.asked.push(format!("open:{}", kind.label()));
        self.open.pop_front()
    }

    fn pick_save(&mut self, kind: FileKind, _suggested: &str) -> Option<PathBuf> {
        self.asked.push(format!("save:{}", kind.label()));
        self.save.pop_front()
    }

    fn open_link(&mut self, url: &str) -> Result<(), String> {
        self.links.push(url.to_owned());
        Ok(())
    }
}

type Shared = Arc<Mutex<Session<ScriptedHost>>>;

fn config() -> SessionConfig {
    SessionConfig {
        worker_exe: dgd_dataworker::client::default_worker_path()
            .ok()
            .filter(|p| p.exists()),
        render_worker_exe: docugrid_renderworker::client::default_worker_path()
            .ok()
            .filter(|p| p.exists()),
        layout_in_app: Some(docugrid_core::layout_in_app()),
        preview_timeout: Duration::from_secs(120),
        export_timeout: Duration::from_secs(300),
        // Lighter key stretching than the app keeps the tests quick; the
        // file format and checks are the same.
        kdf: KdfParams {
            m_cost_kib: 64 * 1024,
            t_cost: 3,
            p_cost: 1,
        },
        app_version: env!("CARGO_PKG_VERSION").to_owned(),
        crash_guard: false,
        // A fixed key, so files the tests save carry a "saved here" mark.
        view_key: Some([7; 32]),
        // Stand-in "installed fonts" folder for the page view tests.
        font_dirs: std::env::var_os("DOCUGRID_FONT_DIR")
            .map(PathBuf::from)
            .into_iter()
            .collect(),
        // The recent list lasts as long as the test's server.
        recent_list: None,
        recovery_dir: std::env::var_os("DOCUGRID_RECOVERY_DIR").map(PathBuf::from),
        reviews_dir: std::env::var_os("DOCUGRID_REVIEWS_DIR").map(PathBuf::from),
        // As fetched by scripts/fetch-dictionaries, two folders above the
        // UI's; a build folder has none beside the program.
        dictionaries: std::env::var_os("DOCUGRID_DICTIONARIES")
            .map(PathBuf::from)
            .or_else(|| {
                Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../dictionaries"))
            }),
        writing_file: None,
        // The shipped ones.
        templates: Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../templates")),
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(ui) = args.next().map(PathBuf::from) else {
        eprintln!("usage: docugrid-harness <ui-dir> [port]");
        std::process::exit(2);
    };
    let port: u16 = args.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let session = match Session::new(ScriptedHost::default(), config()) {
        Ok(s) => Arc::new(Mutex::new(s)),
        Err(e) => {
            eprintln!("could not start the app core: {e}");
            std::process::exit(1);
        }
    };
    let listener = match TcpListener::bind(("127.0.0.1", port)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("could not listen: {e}");
            std::process::exit(1);
        }
    };
    let port = listener.local_addr().map(|a| a.port()).unwrap_or(port);
    println!("LISTENING {port}");
    let _ = std::io::stdout().flush();
    for stream in listener.incoming().flatten() {
        let session = Arc::clone(&session);
        let ui = ui.clone();
        std::thread::spawn(move || {
            if let Err(e) = serve(stream, &ui, &session) {
                eprintln!("request failed: {e}");
            }
        });
    }
}

struct HttpRequest {
    method: String,
    path: String,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> std::io::Result<HttpRequest> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or("").to_owned();
    let path = parts.next().unwrap_or("/").to_owned();
    let mut length = 0usize;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 || header == "\r\n" || header == "\n" {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.trim().eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0; length.min(64 * 1024 * 1024)];
    reader.read_exact(&mut body)?;
    Ok(HttpRequest { method, path, body })
}

fn respond(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\n\
         Content-Security-Policy: {CSP}\r\nX-Content-Type-Options: nosniff\r\n\
         Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn serve(mut stream: TcpStream, ui: &Path, session: &Shared) -> std::io::Result<()> {
    let req = read_request(&mut stream)?;
    let path = req.path.split('?').next().unwrap_or("/");
    match (req.method.as_str(), path) {
        ("GET", "/" | "/index.html") => {
            let html = std::fs::read_to_string(ui.join("index.html"))?;
            // The shim must run before app.js.
            let html = html.replacen(
                "<script src=\"app.js\" defer></script>",
                "<script src=\"/__shim.js\"></script>\n  <script src=\"app.js\" defer></script>",
                1,
            );
            respond(
                &mut stream,
                "200 OK",
                "text/html; charset=utf-8",
                html.as_bytes(),
            )
        }
        ("GET", "/__shim.js") => respond(&mut stream, "200 OK", "text/javascript", SHIM.as_bytes()),
        ("GET", "/app.js" | "/app.css") => {
            let name = &path[1..];
            let kind = if name.ends_with(".js") {
                "text/javascript; charset=utf-8"
            } else {
                "text/css; charset=utf-8"
            };
            let bytes = std::fs::read(ui.join(name))?;
            respond(&mut stream, "200 OK", kind, &bytes)
        }
        ("GET", font) if font.starts_with("/fonts/") => {
            // The editor's local fonts; plain file names only.
            let name = &font["/fonts/".len()..];
            let plain = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.')
                && !name.contains("..");
            let bytes = if plain && name.ends_with(".ttf") {
                std::fs::read(ui.join("fonts").join(name)).ok()
            } else {
                None
            };
            match bytes {
                Some(bytes) => respond(&mut stream, "200 OK", "font/ttf", &bytes),
                None => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
            }
        }
        ("GET", pic) if pic.starts_with("/help/img/") => {
            // The user guide's pictures (part 6-5); plain file names only.
            let name = &pic["/help/img/".len()..];
            let plain = !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.')
                && !name.contains("..");
            let kind = if name.ends_with(".jpg") {
                Some("image/jpeg")
            } else if name.ends_with(".png") {
                Some("image/png")
            } else {
                None
            };
            let bytes = match kind {
                Some(_) if plain => std::fs::read(ui.join("help").join("img").join(name)).ok(),
                _ => None,
            };
            match (bytes, kind) {
                (Some(bytes), Some(kind)) => respond(&mut stream, "200 OK", kind, &bytes),
                _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
            }
        }
        ("GET", "/app_info") => {
            let body = json!({ "name": "DocuGrid", "version": env!("CARGO_PKG_VERSION"), "build_phase": "Phase 4: Desktop UI" });
            respond(
                &mut stream,
                "200 OK",
                "application/json",
                body.to_string().as_bytes(),
            )
        }
        ("POST", "/ipc") => {
            let request = String::from_utf8_lossy(&req.body).into_owned();
            let step = match session.lock() {
                Ok(mut s) => s.handle_json(&request),
                Err(_) => Step::Reply(Response::error("the app core stopped")),
            };
            let answer = match step {
                Step::Reply(r) => r,
                Step::Later(job) => job(),
            };
            let body = serde_json::to_string(&answer).unwrap_or_default();
            respond(&mut stream, "200 OK", "application/json", body.as_bytes())
        }
        ("POST", "/__test/dialog") => {
            let v: Value = serde_json::from_slice(&req.body).unwrap_or(Value::Null);
            let file = v["path"].as_str().map(PathBuf::from);
            if let (Ok(mut s), Some(file)) = (session.lock(), file) {
                let host = s.host_mut();
                if v["kind"] == "save" {
                    host.save.push_back(file);
                } else {
                    host.open.push_back(file);
                }
            }
            respond(&mut stream, "200 OK", "application/json", b"{}")
        }
        ("GET", "/__test/host") => {
            let body = match session.lock() {
                Ok(mut s) => {
                    let host = s.host_mut();
                    json!({ "links": host.links, "asked": host.asked, "pending_open": host.open.len(), "pending_save": host.save.len() })
                }
                Err(_) => json!({}),
            };
            respond(
                &mut stream,
                "200 OK",
                "application/json",
                body.to_string().as_bytes(),
            )
        }
        _ => respond(&mut stream, "404 Not Found", "text/plain", b"not found"),
    }
}
