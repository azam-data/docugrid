//! Test fixtures (feature `fixtures`): an **unrestricted** in-process DuckDB
//! used only to write sample Parquet/CSV files for tests and the Windows
//! checklist tool. Never compiled into DocuGrid.

use std::path::Path;

use crate::duck::{DuckError, DuckLib};

/// Writes a Parquet file of `rows` synthetic loan rows
/// (`loan_id, branch, product, disbursed, balance, npl`).
pub fn write_loans_parquet(lib: &DuckLib, path: &Path, rows: u64) -> Result<(), DuckError> {
    let db = lib.open_in_memory(&[
        ("autoinstall_known_extensions".into(), "false".into()),
        ("autoload_known_extensions".into(), "false".into()),
    ])?;
    let c = db.connect()?;
    let p = path.to_string_lossy().replace('\'', "''");
    c.execute_internal(&format!(
        "COPY (SELECT range AS loan_id, \
           'Branch ' || (range % 97)::VARCHAR AS branch, \
           ['SME', 'Retail', 'Corporate', 'Agri'][(range % 4) + 1] AS product, \
           DATE '2020-01-01' + (range % 2000)::INTEGER AS disbursed, \
           round(((range * 7919) % 1000000) / 7.0, 2) AS balance, \
           (range % 23 = 0) AS npl \
         FROM range({rows})) TO '{p}' (FORMAT parquet)"
    ))?;
    Ok(())
}

/// Opens the library for fixtures: `DOCUGRID_DUCKDB` or next to the
/// running executable's folder (and its parent, for test binaries in
/// `target/<profile>/deps`).
pub fn fixture_lib() -> Result<DuckLib, DuckError> {
    let expected = crate::duck::expected_sha256()
        .ok_or_else(|| DuckError::Load("no pinned DuckDB hash for this platform".into()))?;
    if let Some(p) = std::env::var_os("DOCUGRID_DUCKDB") {
        return DuckLib::load_verified(Path::new(&p), expected);
    }
    let exe = std::env::current_exe().map_err(|e| DuckError::Load(e.to_string()))?;
    let mut dir = exe.parent();
    for _ in 0..2 {
        if let Some(d) = dir {
            let candidate = d.join(crate::duck::LIBRARY_FILE_NAME);
            if candidate.exists() {
                return DuckLib::load_verified(&candidate, expected);
            }
            dir = d.parent();
        }
    }
    Err(DuckError::Load(format!(
        "{} not found next to the test binary; run scripts/fetch-duckdb",
        crate::duck::LIBRARY_FILE_NAME
    )))
}
