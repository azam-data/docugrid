//! Pasted text and Excel sheets → a typed DuckDB table.
//!
//! Both run inside the sandboxed worker, so a hostile workbook or a huge
//! paste is parsed under the Job Object's memory cap.
//!
//! The parser for pasted text is a small RFC 4180 reader (quotes, doubled
//! quotes, CRLF/LF) with delimiter detection (tab, comma, semicolon, pipe)
//! and header detection. Column types are inferred from all values:
//! BIGINT, DOUBLE (accepting `1,234.50` and `(1,234.50)` as finance tools
//! write them), BOOLEAN, DATE (`YYYY-MM-DD`), otherwise VARCHAR.

use docugrid_pipeline::{ColumnName, Delimiter, is_iso_date, quote_ident};

/// Most columns accepted.
pub const MAX_COLUMNS: usize = 1_024;
/// Most data rows accepted from one paste or sheet.
pub const MAX_ROWS: usize = 2_000_000;
/// Longest cell, in bytes.
pub const MAX_CELL_BYTES: usize = 32 * 1024;

/// A parsed grid, before typing.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    /// Column names (validated, unique).
    pub columns: Vec<ColumnName>,
    /// Inferred DuckDB types.
    pub types: Vec<ColumnType>,
    /// Normalised cell text (`None` = empty).
    pub rows: Vec<Vec<Option<String>>>,
    /// Delimiter used (text only).
    pub delimiter: Option<char>,
    /// Whether the first row was taken as the header.
    pub header: bool,
}

/// Inferred column types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnType {
    /// 64-bit integer.
    BigInt,
    /// Double.
    Double,
    /// Boolean.
    Boolean,
    /// Calendar date.
    Date,
    /// Timestamp (Excel date-times).
    Timestamp,
    /// Text.
    Varchar,
}

impl ColumnType {
    /// DuckDB type name.
    #[must_use]
    pub fn sql(self) -> &'static str {
        match self {
            ColumnType::BigInt => "BIGINT",
            ColumnType::Double => "DOUBLE",
            ColumnType::Boolean => "BOOLEAN",
            ColumnType::Date => "DATE",
            ColumnType::Timestamp => "TIMESTAMP",
            ColumnType::Varchar => "VARCHAR",
        }
    }
}

/// Ingest failure.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct IngestError(pub String);

fn err(s: impl Into<String>) -> IngestError {
    IngestError(s.into())
}

/// Splits text into records with the given delimiter (RFC 4180 quoting).
pub fn split_records(text: &str, delim: char) -> Result<Vec<Vec<String>>, IngestError> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started_quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
        } else if c == '"' && field.is_empty() && !field_started_quoted {
            in_quotes = true;
            field_started_quoted = true;
        } else if c == delim {
            record.push(std::mem::take(&mut field));
            field_started_quoted = false;
        } else if c == '\r' || c == '\n' {
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
            }
            record.push(std::mem::take(&mut field));
            field_started_quoted = false;
            records.push(std::mem::take(&mut record));
        } else {
            field.push(c);
        }
        if field.len() > MAX_CELL_BYTES {
            return Err(err("a cell is longer than 32 KB"));
        }
        if record.len() > MAX_COLUMNS {
            return Err(err("more than 1,024 columns"));
        }
        if records.len() > MAX_ROWS + 1 {
            return Err(err("more than 2,000,000 rows; aggregate before pasting"));
        }
    }
    if in_quotes {
        return Err(err("a quoted value is not closed"));
    }
    if !field.is_empty() || !record.is_empty() || field_started_quoted {
        record.push(field);
        records.push(record);
    }
    // Drop fully blank trailing lines.
    while records
        .last()
        .is_some_and(|r| r.iter().all(|f| f.trim().is_empty()))
    {
        records.pop();
    }
    Ok(records)
}

/// Picks the delimiter whose field count is largest and most consistent over
/// the first 50 lines.
#[must_use]
pub fn detect_delimiter(text: &str) -> char {
    let sample: String = text.lines().take(50).collect::<Vec<_>>().join("\n");
    let mut best = ('\t', 0usize);
    for d in ['\t', ',', ';', '|'] {
        let Ok(recs) = split_records(&sample, d) else {
            continue;
        };
        if recs.is_empty() {
            continue;
        }
        let first = recs[0].len();
        if first < 2 {
            continue;
        }
        let consistent = recs.iter().filter(|r| r.len() == first).count();
        // Score: consistent lines × columns.
        let score = consistent * first;
        if score > best.1 {
            best = (d, score);
        }
    }
    best.0
}

/// Normalises a number as finance tools write it: `1,234.50`, `(1,234.50)`,
/// `-1234`, ` 12 `. Returns plain `-1234.50` style text, or `None`.
#[must_use]
pub fn normalise_number(s: &str) -> Option<String> {
    let t = s.trim();
    let (neg, body) = if let Some(inner) = t.strip_prefix('(').and_then(|x| x.strip_suffix(')')) {
        (true, inner.trim())
    } else if let Some(rest) = t.strip_prefix('-') {
        (true, rest)
    } else {
        (false, t.strip_prefix('+').unwrap_or(t))
    };
    if body.is_empty() {
        return None;
    }
    let (int, frac) = match body.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (body, None),
    };
    if let Some(f) = frac
        && (f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    let digits: String = if int.contains(',') {
        let groups: Vec<&str> = int.split(',').collect();
        let ok = !groups[0].is_empty()
            && groups[0].len() <= 3
            && groups[1..].iter().all(|g| g.len() == 3)
            && groups.iter().all(|g| g.bytes().all(|b| b.is_ascii_digit()));
        if !ok {
            return None;
        }
        groups.concat()
    } else {
        if int.is_empty() && frac.is_none() {
            return None;
        }
        if !int.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        int.to_owned()
    };
    let mut out = String::new();
    if neg {
        out.push('-');
    }
    out.push_str(if digits.is_empty() { "0" } else { &digits });
    if let Some(f) = frac {
        out.push('.');
        out.push_str(f);
    }
    Some(out)
}

fn infer(values: &[Option<&str>]) -> ColumnType {
    let present: Vec<&str> = values.iter().flatten().copied().collect();
    if present.is_empty() {
        return ColumnType::Varchar;
    }
    let all = |f: &dyn Fn(&str) -> bool| present.iter().all(|v| f(v));
    if all(&|v| normalise_number(v).is_some_and(|n| !n.contains('.') && n.parse::<i64>().is_ok())) {
        ColumnType::BigInt
    } else if all(&|v| {
        normalise_number(v).is_some_and(|n| n.parse::<f64>().is_ok_and(f64::is_finite))
    }) {
        ColumnType::Double
    } else if all(&|v| matches!(v.trim().to_ascii_lowercase().as_str(), "true" | "false")) {
        ColumnType::Boolean
    } else if all(&|v| is_iso_date(v.trim())) {
        ColumnType::Date
    } else if all(&|v| is_iso_timestamp(v.trim())) {
        ColumnType::Timestamp
    } else {
        ColumnType::Varchar
    }
}

fn is_iso_timestamp(s: &str) -> bool {
    s.len() >= 19
        && is_iso_date(&s[..10])
        && s.as_bytes()[10] == b' '
        && s[11..]
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b':' || b == b'.')
}

/// Builds names: header cells where valid and unique, else "Column N".
fn column_names(header: Option<&[String]>, n: usize) -> Vec<ColumnName> {
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let proposed = header
            .and_then(|h| h.get(i))
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .and_then(|s| ColumnName::new(s).ok())
            .filter(|c| !seen.contains(&c.as_str().to_lowercase()));
        let name = proposed.unwrap_or_else(|| {
            let mut k = i + 1;
            loop {
                let candidate = format!("Column {k}");
                if !seen.contains(&candidate.to_lowercase()) {
                    break ColumnName::new(&candidate).unwrap_or_else(|_| unreachable_name());
                }
                k += 1;
            }
        });
        seen.insert(name.as_str().to_lowercase());
        out.push(name);
    }
    out
}

fn unreachable_name() -> ColumnName {
    // "Column N" is always a valid name; kept total so there is no panic path.
    ColumnName::new("Column").unwrap_or_else(|_| unreachable_name())
}

/// Turns raw records into a typed grid. `header`: `Some` forces, `None` detects.
pub fn grid_from_records(
    mut records: Vec<Vec<String>>,
    header: Option<bool>,
    delimiter: Option<char>,
) -> Result<Grid, IngestError> {
    if records.is_empty() {
        return Err(err("there is no data"));
    }
    let width = records.iter().map(Vec::len).max().unwrap_or(0);
    if width == 0 {
        return Err(err("there is no data"));
    }
    let header = header.unwrap_or_else(|| {
        let first = &records[0];
        let mut seen = std::collections::BTreeSet::new();
        records.len() > 1
            && first.len() == width
            && first.iter().all(|c| {
                let t = c.trim();
                !t.is_empty() && normalise_number(t).is_none() && seen.insert(t.to_lowercase())
            })
    });
    let head = if header {
        Some(records.remove(0))
    } else {
        None
    };
    if records.len() > MAX_ROWS {
        return Err(err("more than 2,000,000 rows; aggregate before importing"));
    }
    let columns = column_names(head.as_deref(), width);
    let mut types = Vec::with_capacity(width);
    for c in 0..width {
        let col: Vec<Option<&str>> = records
            .iter()
            .map(|r| {
                r.get(c)
                    .map(String::as_str)
                    .filter(|s| !s.trim().is_empty())
            })
            .collect();
        types.push(infer(&col));
    }
    let rows = records
        .into_iter()
        .map(|r| {
            (0..width)
                .map(|c| {
                    let v = r.get(c).map(|s| s.trim()).filter(|s| !s.is_empty())?;
                    Some(match types[c] {
                        ColumnType::BigInt | ColumnType::Double => {
                            normalise_number(v).unwrap_or_else(|| v.to_owned())
                        }
                        ColumnType::Boolean => v.to_ascii_lowercase(),
                        _ => v.to_owned(),
                    })
                })
                .collect()
        })
        .collect();
    Ok(Grid {
        columns,
        types,
        rows,
        delimiter,
        header,
    })
}

/// Parses pasted text.
pub fn parse_text(
    text: &str,
    delimiter: Delimiter,
    header: Option<bool>,
) -> Result<Grid, IngestError> {
    if text.len() > crate::protocol::MAX_PASTE_BYTES {
        return Err(err("the pasted data is larger than 32 MB"));
    }
    if text.contains('\0') {
        return Err(err("the pasted data contains NUL characters"));
    }
    let d = delimiter.char().unwrap_or_else(|| detect_delimiter(text));
    let records = split_records(text, d)?;
    grid_from_records(records, header, Some(d))
}

/// `CREATE OR REPLACE TABLE "src_<id>" (...)` for a grid.
#[must_use]
pub fn create_table_sql(table: &str, grid: &Grid) -> String {
    let cols: Vec<String> = grid
        .columns
        .iter()
        .zip(&grid.types)
        .map(|(n, t)| format!("{} {}", n.quoted(), t.sql()))
        .collect();
    format!(
        "CREATE OR REPLACE TABLE {} ({})",
        quote_ident(table),
        cols.join(", ")
    )
}

/// Excel serial date-time (1900 system) → `YYYY-MM-DD` or
/// `YYYY-MM-DD HH:MM:SS`.
#[must_use]
pub fn excel_serial_to_iso(serial: f64) -> Option<String> {
    if !serial.is_finite() || !(0.0..2_958_466.0).contains(&serial) {
        return None;
    }
    let days = serial.floor() as i64;
    let secs = ((serial - serial.floor()) * 86_400.0).round() as i64;
    // 1899-12-30 is serial 0 (absorbs Excel's 1900 leap-year bug for dates
    // after 1900-03-01).
    let (y, m, d) = civil_from_days(days - 25_569)?; // 25569 = 1970-01-01
    if secs == 0 {
        Some(format!("{y:04}-{m:02}-{d:02}"))
    } else {
        let secs = secs.min(86_399);
        Some(format!(
            "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
            secs / 3600,
            (secs / 60) % 60,
            secs % 60
        ))
    }
}

/// Days since 1970-01-01 → (year, month, day) (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> Option<(i64, u32, u32)> {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = u32::try_from(doy - (153 * mp + 2) / 5 + 1).ok()?;
    let m = u32::try_from(if mp < 10 { mp + 3 } else { mp - 9 }).ok()?;
    let y = if m <= 2 { y + 1 } else { y };
    (1..=9999).contains(&y).then_some((y, m, d))
}

/// Reads one sheet of an Excel workbook with `calamine`.
pub fn read_excel(
    path: &std::path::Path,
    sheet: Option<&str>,
    header: bool,
) -> Result<Grid, IngestError> {
    use calamine::{Data, Reader, open_workbook_auto};
    let meta = std::fs::metadata(path).map_err(|e| err(format!("cannot read the file: {e}")))?;
    if meta.len() > 200 * 1024 * 1024 {
        return Err(err("the workbook is larger than 200 MB"));
    }
    let mut wb =
        open_workbook_auto(path).map_err(|e| err(format!("not a readable workbook: {e}")))?;
    let name = match sheet {
        Some(s) => s.to_owned(),
        None => wb
            .sheet_names()
            .first()
            .cloned()
            .ok_or_else(|| err("the workbook has no sheets"))?,
    };
    let range = wb
        .worksheet_range(&name)
        .map_err(|e| err(format!("cannot read sheet {name:?}: {e}")))?;
    let (h, w) = range.get_size();
    if w > MAX_COLUMNS {
        return Err(err("more than 1,024 columns"));
    }
    if h > MAX_ROWS + 1 {
        return Err(err("more than 2,000,000 rows; aggregate before importing"));
    }
    let records: Vec<Vec<String>> = range
        .rows()
        .map(|row| {
            row.iter()
                .map(|c| match c {
                    Data::Empty | Data::Error(_) => String::new(),
                    Data::String(s) => s.chars().take(MAX_CELL_BYTES).collect(),
                    Data::Int(i) => i.to_string(),
                    Data::Float(f) => {
                        if f.fract() == 0.0 && f.abs() < 9.0e15 {
                            format!("{}", *f as i64)
                        } else {
                            f.to_string()
                        }
                    }
                    Data::Bool(b) => b.to_string(),
                    Data::DateTime(dt) => excel_serial_to_iso(dt.as_f64()).unwrap_or_default(),
                    Data::DateTimeIso(s) | Data::DurationIso(s) => s.clone(),
                })
                .collect()
        })
        .collect();
    grid_from_records(records, Some(header), None)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn quoting_and_lines() {
        let r = split_records("a,\"b,c\",\"d\"\"e\"\r\n1,2,3\n", ',').unwrap();
        assert_eq!(r, vec![vec!["a", "b,c", "d\"e"], vec!["1", "2", "3"]]);
        assert!(split_records("\"open", ',').is_err());
    }

    #[test]
    fn detects_tabs_from_excel_paste() {
        let t = "Branch\tLoans\tNPL %\nGulshan\t1,250.50\t3.2\nMotijheel\t(300.00)\t4.1\n";
        assert_eq!(detect_delimiter(t), '\t');
        let g = parse_text(t, Delimiter::Auto, None).unwrap();
        assert!(g.header);
        assert_eq!(g.columns[1].as_str(), "Loans");
        assert_eq!(
            g.types,
            vec![ColumnType::Varchar, ColumnType::Double, ColumnType::Double]
        );
        assert_eq!(g.rows[1][1].as_deref(), Some("-300.00"));
    }

    #[test]
    fn numbers() {
        assert_eq!(
            normalise_number("1,234,567.89").as_deref(),
            Some("1234567.89")
        );
        assert_eq!(normalise_number("(12)").as_deref(), Some("-12"));
        assert_eq!(normalise_number(".5").as_deref(), Some("0.5"));
        for bad in ["1,23", "12,3456", "abc", "1.2.3", "", "-", "1e5", "১২"] {
            assert!(normalise_number(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn header_detection_and_names() {
        let g = parse_text("1;2\n3;4\n", Delimiter::Auto, None).unwrap();
        assert!(!g.header);
        assert_eq!(g.columns[0].as_str(), "Column 1");
        let g = parse_text("a,a,\n1,2,3\n", Delimiter::Comma, Some(true)).unwrap();
        let names: Vec<&str> = g.columns.iter().map(ColumnName::as_str).collect();
        assert_eq!(names, ["a", "Column 2", "Column 3"]);
    }

    #[test]
    fn excel_dates() {
        assert_eq!(excel_serial_to_iso(45_658.0).as_deref(), Some("2025-01-01"));
        assert_eq!(
            excel_serial_to_iso(45_658.5).as_deref(),
            Some("2025-01-01 12:00:00")
        );
        assert_eq!(excel_serial_to_iso(-1.0), None);
    }
}
