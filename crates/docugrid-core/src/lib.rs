//! DocuGrid application core (Phase 4).
//!
//! The desktop UI talks to Rust through one typed IPC channel: every call
//! is a JSON [`ipc::Request`] and every answer an [`ipc::Response`]. Both
//! refuse unknown fields, every document edit is a validated
//! [`docugrid_ast::Command`], and nothing the frontend receives contains a
//! file-system path: files are chosen in native dialogs on the Rust side
//! ([`Host`]) and shown to the UI by file name only.
//!
//! A [`Session`] owns the one open document: its package, undo history,
//! theme, calculation workbook, charts, data pipelines, Trust Gate and the
//! sandboxed data worker. Long jobs (live preview, PDF export) are prepared
//! while the session is locked and run after the lock is released
//! ([`Step::Later`]), so typing never waits for Typst.

#![forbid(unsafe_code)]

pub mod agent_log;
mod calcdoc;
mod data;
mod difference;
mod docsettings;
mod figures;
mod host;
pub mod ipc;
mod layout;
mod paste;
mod pivot;
mod pivot_arrange;
mod pivot_calculated;
mod pivot_look;
pub mod print;
mod recent;
mod reviews;
mod samples;
mod session;
pub mod sql_history;
pub mod template;
mod util;
mod writing;

pub use agent_log::{AgentEntry, AgentLog, AgentOutcome};
pub use data::{ResolvedData, collect_references};
pub use docugrid_spell::default_dir as default_dictionaries;
pub use host::{FileKind, Host};
pub use layout::{LayoutInApp, layout_in_app};
pub use session::{Job, Session, SessionConfig, Step, TypedBefore, TypedFigures, parse_request};
pub use util::{is_openable_link, pdf_date_now, scrub_paths};
