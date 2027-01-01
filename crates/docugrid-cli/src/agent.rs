//! One agent session: requests in, answers out.

use std::path::PathBuf;

use docugrid_core::ipc::{Request, Response};
use docugrid_core::{AgentOutcome, FileKind, Host, Session, SessionConfig, Step, parse_request};

use crate::grants::{Grants, Level};
use crate::policy::{Policy, policy};

/// The field of a request that asks what the command would do, without doing
/// it. Every command that changes or writes something takes it
/// ([`Policy::takes_dry_run`]).
pub const DRY_RUN: &str = "dry_run";

/// The name written into agent logs.
pub const TOOL: &str = concat!("dgd ", env!("CARGO_PKG_VERSION"));

/// Stands in for the window: instead of dialogs, it hands over the file the
/// request named, once it has checked the folder.
#[derive(Debug, Default)]
pub struct CliHost {
    grants: Grants,
    /// The file the current request named.
    file: Option<PathBuf>,
    /// Set when the command asked for a file.
    asked: Option<FileKind>,
    /// Why the named file was refused.
    refused: Option<String>,
}

impl CliHost {
    /// A host for these folders.
    #[must_use]
    pub fn new(grants: Grants) -> Self {
        Self {
            grants,
            ..Self::default()
        }
    }
}

impl Host for CliHost {
    fn pick_open(&mut self, kind: FileKind) -> Option<PathBuf> {
        self.asked = Some(kind);
        let path = self.file.take()?;
        if kind == FileKind::Keyfile {
            self.refused = Some("passphrases and keyfiles are for people".into());
            return None;
        }
        match self.grants.check_open(&path, kind) {
            Ok(p) => Some(p),
            Err(e) => {
                self.refused = Some(e);
                None
            }
        }
    }

    fn pick_save(&mut self, kind: FileKind, _suggested: &str) -> Option<PathBuf> {
        self.asked = Some(kind);
        let path = self.file.take()?;
        if kind == FileKind::Keyfile {
            self.refused = Some("passphrases and keyfiles are for people".into());
            return None;
        }
        match self.grants.check_write(&path, kind) {
            Ok(p) => Some(p),
            Err(e) => {
                self.refused = Some(e);
                None
            }
        }
    }

    fn open_link(&mut self, _url: &str) -> Result<(), String> {
        Err("agents can't open links outside DocuGrid".into())
    }
}

/// An answer to an agent: the app's own, with a warning ahead of it where
/// there is one.
#[derive(Debug, serde::Serialize)]
struct Answer {
    #[serde(skip_serializing_if = "Option::is_none")]
    warning: Option<String>,
    #[serde(flatten)]
    response: Response,
}

impl From<Response> for Answer {
    fn from(response: Response) -> Self {
        Self {
            warning: None,
            response,
        }
    }
}

/// A headless DocuGrid session driven by an agent.
#[derive(Debug)]
pub struct Agent {
    session: Session<CliHost>,
}

fn error_json(message: &str) -> String {
    serde_json::to_string(&Response::error(message))
        .unwrap_or_else(|_| r#"{"kind":"error","message":"internal error"}"#.to_owned())
}

impl Agent {
    /// A session with a new untitled document.
    ///
    /// # Errors
    /// When the session can't start.
    pub fn new(grants: Grants, config: SessionConfig) -> Result<Self, String> {
        Ok(Self {
            session: Session::new(CliHost::new(grants), config)?,
        })
    }

    /// The session (tests look inside).
    pub fn session_mut(&mut self) -> &mut Session<CliHost> {
        &mut self.session
    }

    /// Handles one request line and returns one answer line (JSON, no line
    /// break). A request is the app's own request object, plus `"file"`
    /// for commands that open or write a file, and [`DRY_RUN`] to be told
    /// what a command would do (rule 6).
    pub fn run_line(&mut self, line: &str) -> String {
        if line.len() > docugrid_core::ipc::MAX_REQUEST_BYTES {
            return error_json("request too large");
        }
        let mut value: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(e) => return error_json(&format!("invalid request: {e}")),
        };
        let Some(object) = value.as_object_mut() else {
            return error_json("invalid request: a request is a JSON object");
        };
        let file = match object.remove("file") {
            None | Some(serde_json::Value::Null) => None,
            Some(serde_json::Value::String(s)) if !s.is_empty() => Some(PathBuf::from(s)),
            Some(_) => return error_json("invalid request: \"file\" is a path, as text"),
        };
        let dry_run = match object.remove(DRY_RUN) {
            None | Some(serde_json::Value::Null) => false,
            Some(serde_json::Value::Bool(on)) => on,
            Some(_) => return error_json("invalid request: \"dry_run\" is true or false"),
        };
        let request = match parse_request(&value.to_string()) {
            Ok(r) => r,
            Err(e) => return error_json(&format!("invalid request: {e}")),
        };
        let answer = self.run(request, file, dry_run);
        serde_json::to_string(&answer).unwrap_or_else(|_| error_json("internal error"))
    }

    /// Handles one parsed request. An answer to a command that typed figures
    /// itself has a warning with it (rule 5).
    fn run(&mut self, request: Request, file: Option<PathBuf>, dry_run: bool) -> Answer {
        let (name, policy) = policy(&request);
        let detail = match &request {
            Request::Edit { label, .. } => label.clone(),
            _ => String::new(),
        };
        if let Err(message) = self.check(name, policy, file.as_ref()) {
            if !dry_run && (policy.logged() || matches!(policy, Policy::PeopleOnly(_))) {
                self.session
                    .record_agent_action(TOOL, name, AgentOutcome::Refused, &message);
            }
            return Response::error(message).into();
        }
        if dry_run {
            if !policy.takes_dry_run() {
                let message = format!("{name} only looks, so it doesn't take \"{DRY_RUN}\"");
                return Response::error(message).into();
            }
            // Not in the agent log: it did nothing.
            let ((response, typed), _) =
                self.with_file(name, file, |session| session.dry_run(request));
            return Answer {
                warning: typed.map(|t| t.warning),
                response,
            };
        }
        // Only `Change` puts words of the agent's own in the file.
        let typed = (policy == Policy::Change)
            .then(|| self.session.typed_before(&request))
            .flatten();
        // A save is noted first, so the note is inside the file it writes.
        let noted_first = policy == Policy::Save;
        if noted_first {
            self.session
                .record_agent_action(TOOL, name, AgentOutcome::Done, &detail);
        }
        let ((response, ()), stopped) = self.with_file(name, file, |session| {
            let response = match session.handle(request) {
                Step::Reply(r) => r,
                Step::Later(job) => job(),
            };
            (response, ())
        });
        let mut outcome = stopped.unwrap_or(AgentOutcome::Done);
        let mut note = detail;
        if let Response::Error { message, .. } = &response {
            if outcome == AgentOutcome::Done {
                outcome = AgentOutcome::Failed;
            }
            note.clone_from(message);
        }
        if noted_first {
            if outcome == AgentOutcome::Done {
                return response.into();
            }
            self.session.forget_last_agent_action();
        }
        let typed = typed
            .filter(|_| outcome == AgentOutcome::Done)
            .and_then(|before| self.session.typed_since(&before));
        if let Some(typed) = &typed {
            // How many, not which: the log has nothing of the text.
            let figures = match typed.count {
                1 => "1 figure typed by hand".to_owned(),
                n => format!("{n} figures typed by hand"),
            };
            note = match note.as_str() {
                "" => figures,
                label => format!("{figures}: {label}"),
            };
        }
        if policy.logged() {
            self.session.record_agent_action(TOOL, name, outcome, &note);
        }
        Answer {
            warning: typed.map(|t| t.warning),
            response,
        }
    }

    /// Runs `work` with the file that the command named in place of the
    /// window's dialogs. When it was refused, or none was named, the answer
    /// says so, and how that is logged comes beside it.
    fn with_file<T>(
        &mut self,
        name: &str,
        file: Option<PathBuf>,
        work: impl FnOnce(&mut Session<CliHost>) -> (Response, T),
    ) -> ((Response, T), Option<AgentOutcome>) {
        let named = file.is_some();
        let host = self.session.host_mut();
        host.file = file;
        host.asked = None;
        host.refused = None;
        let (response, more) = work(&mut self.session);
        let host = self.session.host_mut();
        host.file = None;
        let asked = host.asked.take();
        if let Some(message) = host.refused.take() {
            return (
                (Response::error(message), more),
                Some(AgentOutcome::Refused),
            );
        }
        if let (Some(kind), false, Response::Cancelled) = (asked, named, &response) {
            let message = format!(
                "{name} needs \"file\": a {} inside a folder this agent was given",
                kind.label()
            );
            return ((Response::error(message), more), Some(AgentOutcome::Failed));
        }
        ((response, more), None)
    }

    fn check(&mut self, name: &str, policy: Policy, file: Option<&PathBuf>) -> Result<(), String> {
        if let Policy::PeopleOnly(reason) = policy {
            return Err(format!("{name} is for people only: {reason}"));
        }
        if file.is_some() && !policy.takes_file() {
            return Err(format!("{name} doesn't take \"file\""));
        }
        if name == "save" {
            let current = self.session.document_path().map(PathBuf::from);
            match (current, file) {
                (Some(_), Some(_)) => {
                    return Err("this document already has a file: use save_as to save it under another name".into());
                }
                (Some(path), None) => {
                    // Saving over the file it came from: that folder must
                    // be an --edit one.
                    self.session
                        .host_mut()
                        .grants
                        .check_write(&path, FileKind::Document)
                        .map_err(|_| {
                            format!(
                                "this document's folder is not one this agent may save in ({}); use save_as",
                                Level::Edit.flag()
                            )
                        })?;
                }
                (None, _) => {}
            }
        }
        Ok(())
    }
}
