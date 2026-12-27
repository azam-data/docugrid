//! Sample figures (Phase 12): which tables still hold the figures that came
//! with a template. The report keeps a mark of each such table's values
//! ([`Document::sample_data`]); a table whose values still give one of the
//! marks holds them still, whatever it is called now and however often it
//! was changed and put back.

use docugrid_ast::Document;
use docugrid_calc::{CalcValue, CalcWorkbook};

/// The mark of a table's values.
pub(crate) fn mark(calc: &CalcWorkbook, table: &str) -> Option<String> {
    let text = table_text(calc, table)?;
    let mut hex = blake3::hash(text.as_bytes()).to_hex().to_string();
    hex.truncate(docugrid_ast::SAMPLE_MARK_CHARS);
    Some(hex)
}

/// The tables that still hold sample figures, by name.
#[derive(Debug, Clone, Default)]
pub(crate) struct Samples {
    /// Tables whose figures are typed in.
    pub typed: Vec<String>,
    /// Results of pivot tables, right again after a refresh.
    pub pivots: Vec<String>,
}

pub(crate) fn tables<'a>(
    documents: impl Iterator<Item = &'a Document>,
    calc: &CalcWorkbook,
) -> Samples {
    let mut out = Samples::default();
    let marks: Vec<&String> = documents.flat_map(|d| &d.sample_data).collect();
    if marks.is_empty() {
        return out;
    }
    for t in calc.tables() {
        if mark(calc, &t.name).is_some_and(|m| marks.contains(&&m)) {
            let list = if t.source.is_some() {
                &mut out.pivots
            } else {
                &mut out.typed
            };
            list.push(t.name.clone());
        }
    }
    out
}

/// Forgets the marks that no table gives any more.
pub(crate) fn tidy(document: &mut Document, calc: &CalcWorkbook) {
    if document.sample_data.is_empty() {
        return;
    }
    let now: Vec<String> = calc.tables().filter_map(|t| mark(calc, &t.name)).collect();
    document.sample_data.retain(|m| now.contains(m));
}

/// What an export says while there are any.
pub(crate) fn note(samples: Samples) -> Option<String> {
    let tables = [samples.typed, samples.pivots].concat();
    match tables.as_slice() {
        [] => None,
        [one] => Some(format!(
            "the table {one} still has the template's sample figures"
        )),
        [most @ .., last] => Some(format!(
            "the tables {} and {last} still have the template's sample figures",
            most.join(", ")
        )),
    }
}

/// A Calc table's values as tab-separated text with a header row, the way
/// pasted data travels to the data engine.
pub(crate) fn table_text(calc: &CalcWorkbook, table: &str) -> Option<String> {
    let t = calc.table(table)?;
    let clean = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    let mut out = t
        .columns
        .iter()
        .map(|c| clean(c))
        .collect::<Vec<_>>()
        .join("\t");
    out.push('\n');
    for r in 0..t.rows {
        let row = t.header_row + 1 + r;
        let cells: Vec<String> = (0..t.columns.len())
            .map(|c| {
                let col = t.left_col + i32::try_from(c).unwrap_or(0);
                match calc.value(&t.sheet, row, col) {
                    Ok(CalcValue::Number(n)) => n.to_string(),
                    Ok(CalcValue::Text(s)) => clean(&s),
                    Ok(CalcValue::Bool(b)) => if b { "TRUE" } else { "FALSE" }.to_owned(),
                    _ => String::new(),
                }
            })
            .collect();
        out.push_str(&cells.join("\t"));
        out.push('\n');
    }
    Some(out)
}
