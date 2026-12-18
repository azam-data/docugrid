//! `dgd`: DocuGrid's command set for agents and scripts (part 6-3).
//!
//! The same commands the app's window sends, as one JSON request per line
//! in and one JSON answer per line out, with no window. The security gates
//! stay: agents can't trust files, handle passphrases or keyfiles, open
//! windows or links, or clear logs; they work only inside the folders they
//! were given; and every command that changes or writes something goes in
//! the file's agent log.

pub mod agent;
pub mod grants;
pub mod policy;

pub use agent::{Agent, CliHost, TOOL};
pub use grants::{Grants, Level};
pub use policy::{COMMANDS, Policy, policy};
