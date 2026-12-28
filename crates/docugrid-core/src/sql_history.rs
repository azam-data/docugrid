//! The statements run in the SQL editor (Phase 13), kept in the package as
//! `sql_history.json` so that they are there when the report is opened
//! again. Whoever gets the file can read them, so only the statements and
//! their times are kept, never results. Nothing here ever runs by itself: a
//! person puts a statement back in the editor, and running it goes through
//! the same checks as any other.

use docugrid_pipeline::sql::MAX_SQL_BYTES;
use serde::{Deserialize, Serialize};

use crate::agent_log::is_time;

/// Most statements kept; the oldest go first.
pub const MAX_SQL_HISTORY: usize = 100;
/// Most bytes they may have together.
pub const MAX_SQL_HISTORY_BYTES: usize = 256 * 1024;

/// One statement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SqlRun {
    /// When it was last run (UTC, `YYYY-MM-DDTHH:MM:SSZ`).
    pub at: String,
    /// The statement as typed.
    pub sql: String,
}

/// The statements, each one once, the last one run at the end.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SqlHistory {
    pub entries: Vec<SqlRun>,
}

fn is_text(c: char) -> bool {
    !c.is_control() || matches!(c, '\n' | '\t')
}

impl SqlHistory {
    /// Reads `sql_history.json`, refusing anything over the limits.
    ///
    /// # Errors
    /// When the JSON is malformed or breaks a limit.
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        let history: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        let ok = history.entries.len() <= MAX_SQL_HISTORY
            && history.size() <= MAX_SQL_HISTORY_BYTES
            && history.entries.iter().all(|e| {
                is_time(&e.at) && e.sql.len() <= MAX_SQL_BYTES && e.sql.chars().all(is_text)
            });
        if ok {
            Ok(history)
        } else {
            Err("a statement breaks the history's rules".into())
        }
    }

    /// The JSON written into the package.
    ///
    /// # Errors
    /// Never in practice (plain data).
    pub fn to_json(&self) -> Result<Vec<u8>, String> {
        serde_json::to_vec(self).map_err(|e| e.to_string())
    }

    fn size(&self) -> usize {
        self.entries.iter().map(|e| e.sql.len()).sum()
    }

    /// Adds a statement run at `at`, in place of an earlier run of the same
    /// one. One that is empty or too long to run isn't kept.
    pub fn push(&mut self, at: String, sql: &str) {
        let sql: String = sql.trim().chars().filter(|c| is_text(*c)).collect();
        if sql.is_empty() || sql.len() > MAX_SQL_BYTES {
            return;
        }
        self.entries.retain(|e| e.sql != sql);
        self.entries.push(SqlRun { at, sql });
        while self.entries.len() > MAX_SQL_HISTORY || self.size() > MAX_SQL_HISTORY_BYTES {
            self.entries.remove(0);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    const AT: &str = "2026-12-28T03:00:00Z";

    #[test]
    fn a_statement_is_kept_once_and_the_oldest_go_first() {
        let mut h = SqlHistory::default();
        for sql in ["select 1", "select 2", "  select 1\r\n", " \n"] {
            h.push(AT.into(), sql);
        }
        let kept: Vec<_> = h.entries.iter().map(|e| e.sql.as_str()).collect();
        assert_eq!(kept, ["select 2", "select 1"]);

        for i in 0..MAX_SQL_HISTORY {
            h.push(AT.into(), &format!("select {i} as n"));
        }
        assert_eq!(h.entries.len(), MAX_SQL_HISTORY);
        assert_eq!(h.entries[0].sql, "select 0 as n");

        let long = "x".repeat(MAX_SQL_BYTES - 1);
        for i in 0..6 {
            h.push(AT.into(), &format!("{i}{long}"));
        }
        assert_eq!(h.entries.len(), 4);
        h.push(AT.into(), &"x".repeat(MAX_SQL_BYTES + 1));
        assert_eq!(h.entries.len(), 4);
        assert_eq!(SqlHistory::from_json(&h.to_json().unwrap()).unwrap(), h);
    }

    #[test]
    fn a_history_that_breaks_the_rules_is_refused() {
        let read = |json: serde_json::Value| SqlHistory::from_json(json.to_string().as_bytes());
        let run = |at: &str, sql: &str| serde_json::json!({ "at": at, "sql": sql });
        assert!(read(serde_json::json!({ "entries": [run(AT, "select\n\t1")] })).is_ok());
        for bad in [
            serde_json::json!({ "entries": [run("yesterday", "select 1")] }),
            serde_json::json!({ "entries": [run(AT, "select \u{7} 1")] }),
            serde_json::json!({ "entries": [run(AT, &"x".repeat(MAX_SQL_BYTES + 1))] }),
            serde_json::json!({ "entries": vec![run(AT, "select 1"); MAX_SQL_HISTORY + 1] }),
            serde_json::json!({ "entries": [], "rows": [] }),
        ] {
            assert!(read(bad).is_err());
        }
    }
}
