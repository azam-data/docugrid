//! `dgd`: DocuGrid's command set for agents and scripts (part 6-3).
//!
//! The same commands the app's window sends, as one JSON request per line
//! in and one JSON answer per line out, with no window. The security gates
//! stay: agents can't trust files, handle passphrases or keyfiles, open
//! windows or links, or clear logs; they work only inside the folders they
//! were given; and every command that changes or writes something goes in
//! the file's agent log.
//!
//! Part 6-4 adds `dgd mcp`, a local tool server (Model Context Protocol over
//! standard input and output, no network port) offering the same commands
//! as tools, and `dgd schema`, a JSON Schema for every command; `dgd
//! reference` is the same for people to read.

pub mod agent;
pub mod examples;
pub mod grants;
pub mod mcp;
pub mod policy;
pub mod reference;
pub mod schema;
pub mod template;

pub use agent::{Agent, CliHost, DRY_RUN, TOOL};
pub use grants::{Grants, Level};
pub use mcp::{Server, ToolSet};
pub use policy::{COMMANDS, Policy, policy};
pub use schema::{CommandSchema, command_schemas, schema_json};
