//! What agents did to a file through the `dgd` command-line tool (part 6-3).
//!
//! Kept in the package as `agent_log.json`, so whoever opens the file later
//! can see that an agent worked on it and what it did. Only the command's
//! name, its outcome and a short note are kept: never file paths, cell
//! values, passphrases or document text.

use serde::{Deserialize, Serialize};

/// Most entries kept; older ones are counted in [`AgentLog::earlier`].
pub const MAX_AGENT_LOG: usize = 2_000;
const MAX_TOOL: usize = 64;
const MAX_COMMAND: usize = 64;
const MAX_DETAIL: usize = 200;

/// How an agent's command ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentOutcome {
    /// It ran.
    Done,
    /// The tool refused it before it ran (a people-only command, or a file
    /// outside the folders the agent was given).
    Refused,
    /// It ran and failed.
    Failed,
}

/// One agent command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentEntry {
    /// UTC time, `YYYY-MM-DDTHH:MM:SSZ`.
    pub at: String,
    /// The tool and its version, e.g. `dgd 1.0.0`.
    pub tool: String,
    /// The command's name, e.g. `edit` or `export_pdf`.
    pub command: String,
    pub outcome: AgentOutcome,
    /// A short note: an edit's label, or why it was refused or failed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub detail: String,
}

/// The whole log.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentLog {
    /// Entries dropped to keep the log short.
    #[serde(default)]
    pub earlier: u64,
    pub entries: Vec<AgentEntry>,
}

fn clean(text: &str, max: usize) -> String {
    let mut out: String = text.chars().filter(|c| !c.is_control()).take(max).collect();
    if text.chars().filter(|c| !c.is_control()).count() > max {
        out.pop();
        out.push('…');
    }
    out
}

/// Whether `s` is a UTC time, `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn is_time(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 20
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            13 | 16 => *c == b':',
            19 => *c == b'Z',
            _ => c.is_ascii_digit(),
        })
}

impl AgentLog {
    /// Reads `agent_log.json`, refusing anything over the limits.
    ///
    /// # Errors
    /// When the JSON is malformed or breaks a limit.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let log: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if log.entries.len() > MAX_AGENT_LOG {
            return Err("too many entries".into());
        }
        for e in &log.entries {
            let ok = is_time(&e.at)
                && !e.tool.is_empty()
                && e.tool.chars().count() <= MAX_TOOL
                && !e.command.is_empty()
                && e.command.len() <= MAX_COMMAND
                && e.command
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
                && e.detail.chars().count() <= MAX_DETAIL + 1
                && ![&e.tool, &e.detail]
                    .iter()
                    .any(|s| s.chars().any(char::is_control));
            if !ok {
                return Err("an entry breaks the log's rules".into());
            }
        }
        Ok(log)
    }

    /// The JSON written into the package.
    ///
    /// # Errors
    /// Never in practice (plain data).
    pub fn to_json(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }

    /// Adds an entry, dropping the oldest past [`MAX_AGENT_LOG`].
    pub fn push(
        &mut self,
        at: String,
        tool: &str,
        command: &str,
        outcome: AgentOutcome,
        detail: &str,
    ) {
        let command: String = command
            .chars()
            .filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '_')
            .take(MAX_COMMAND)
            .collect();
        self.entries.push(AgentEntry {
            at,
            tool: clean(tool, MAX_TOOL),
            command: if command.is_empty() {
                "unknown".into()
            } else {
                command
            },
            outcome,
            detail: clean(detail, MAX_DETAIL),
        });
        if self.entries.len() > MAX_AGENT_LOG {
            let extra = self.entries.len() - MAX_AGENT_LOG;
            self.entries.drain(..extra);
            self.earlier = self.earlier.saturating_add(extra as u64);
        }
    }

    /// How many agent commands the file has seen.
    #[must_use]
    pub fn total(&self) -> u64 {
        self.earlier.saturating_add(self.entries.len() as u64)
    }

    /// Whether no agent has worked on the file.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.total() == 0
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn round_trips_and_caps() {
        let mut log = AgentLog::default();
        for i in 0..(MAX_AGENT_LOG + 5) {
            log.push(
                "2026-12-18T10:00:00Z".into(),
                "dgd 1.0.0",
                "edit",
                AgentOutcome::Done,
                &format!("step {i}"),
            );
        }
        assert_eq!(log.entries.len(), MAX_AGENT_LOG);
        assert_eq!(log.earlier, 5);
        assert_eq!(log.total(), (MAX_AGENT_LOG + 5) as u64);
        let back = AgentLog::from_json(&log.to_json().unwrap()).unwrap();
        assert_eq!(back, log);
    }

    #[test]
    fn cleans_what_it_keeps() {
        let mut log = AgentLog::default();
        log.push(
            "2026-12-18T10:00:00Z".into(),
            "dgd\n1",
            "Edit/../x",
            AgentOutcome::Refused,
            &"a\u{7}".repeat(500),
        );
        let e = &log.entries[0];
        assert_eq!(e.tool, "dgd1");
        assert_eq!(e.command, "ditx");
        assert_eq!(e.detail.chars().count(), MAX_DETAIL);
        assert!(AgentLog::from_json(&log.to_json().unwrap()).is_ok());
    }

    #[test]
    fn refuses_bad_files() {
        for bad in [
            r#"{"entries":[{"at":"yesterday","tool":"dgd","command":"edit","outcome":"done"}]}"#,
            r#"{"entries":[{"at":"2026-12-18T10:00:00Z","tool":"dgd","command":"Edit","outcome":"done"}]}"#,
            r#"{"entries":[{"at":"2026-12-18T10:00:00Z","tool":"","command":"edit","outcome":"done"}]}"#,
            r#"{"entries":[{"at":"2026-12-18T10:00:00Z","tool":"dgd","command":"edit","outcome":"maybe"}]}"#,
            r#"{"entries":[],"extra":1}"#,
        ] {
            assert!(AgentLog::from_json(bad.as_bytes()).is_err(), "{bad}");
        }
    }
}
