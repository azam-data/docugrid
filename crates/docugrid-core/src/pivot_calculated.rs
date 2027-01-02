//! The calculated fields of a pivot table, in words: "Profit = Sales - Cost".
//! The pivot commands and a template's pivot tables read them here; what a
//! formula means is in `formula.rs` of `docugrid-pipeline`.

use docugrid_pipeline::{Calculated, ColumnName, Limits, read_calculated, split_name};

use crate::pivot::{SUMMARIES, same_name};

/// A calculated field: as it is kept in the layout, and for the steps, with
/// the other fields that it names worked in.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Field {
    pub text: String,
    pub field: Calculated,
}

impl Field {
    pub fn name(&self) -> &ColumnName {
        &self.field.name
    }
}

/// Reads the calculated fields of a pivot table, in any order: one can name
/// another. `columns` are those of the source, and whether each holds numbers.
///
/// # Errors
/// What can't be done, in plain words, with the columns that there are.
pub(crate) fn read_fields(
    texts: &[String],
    columns: &[(ColumnName, bool)],
) -> Result<Vec<Field>, String> {
    let mut names: Vec<String> = columns.iter().map(|(c, _)| c.to_string()).collect();
    for text in texts {
        let (name, _) = split_name(text);
        check_name(name, &names, columns.len())?;
        names.push(name.to_owned());
    }
    let mut waiting = Vec::new();
    for text in texts {
        let read = read_calculated(text, &names).map_err(|e| {
            // Most often a name with a space that is no column's.
            if e.contains("can't be read") {
                format!("{e}. Columns with numbers: {}.", numbers(columns))
            } else {
                e
            }
        })?;
        for c in read.columns() {
            let number = columns.iter().find(|(name, _)| name == c).map(|(_, n)| *n);
            let other = names[columns.len()..].iter().any(|n| n == c.as_str());
            if number == Some(false) {
                return Err(format!(
                    "{}: {c} doesn't hold numbers, so it can't be in a formula. Columns with \
                     numbers: {}.",
                    read.name,
                    numbers(columns)
                ));
            }
            if number.is_none() && !other {
                return Err(format!(
                    "{}: no column called {c}. Columns with numbers: {}.",
                    read.name,
                    numbers(columns)
                ));
            }
        }
        waiting.push((text, read));
    }
    // Those that name no other first, then those that name only them.
    let mut done: Vec<(&String, Calculated)> = Vec::new();
    while !waiting.is_empty() {
        let open: Vec<ColumnName> = waiting.iter().map(|(_, c)| c.name.clone()).collect();
        let (ready, rest): (Vec<_>, Vec<_>) = waiting
            .into_iter()
            .partition(|(_, c)| !c.columns().iter().any(|n| open.contains(n)));
        if ready.is_empty() {
            let open: Vec<&str> = open.iter().map(ColumnName::as_str).collect();
            return Err(format!(
                "{}: a calculated field can't be worked out from itself.",
                open.join(", ")
            ));
        }
        let known: Vec<Calculated> = done.iter().map(|(_, c)| c.clone()).collect();
        for (text, field) in ready {
            let field = field.with(&known);
            field
                .validate(&Limits::default())
                .map_err(|e| e.to_string())?;
            done.push((text, field));
        }
        waiting = rest;
    }
    // As they were given.
    let as_kept = |text: &String| {
        let found = done.iter().find(|(t, _)| std::ptr::eq(*t, text))?;
        let formula = split_name(text).1?.trim();
        Some(Field {
            text: format!("{} = {formula}", found.1.name),
            field: found.1.clone(),
        })
    };
    Ok(texts.iter().filter_map(as_kept).collect())
}

fn numbers(columns: &[(ColumnName, bool)]) -> String {
    let named: Vec<&str> = columns
        .iter()
        .filter(|(_, number)| *number)
        .map(|(c, _)| c.as_str())
        .collect();
    if named.is_empty() {
        "none".to_owned()
    } else {
        named.join(", ")
    }
}

/// A name of its own, that no column, other field or summary has. The first
/// `columns` of `names` are the source's.
fn check_name(name: &str, names: &[String], columns: usize) -> Result<(), String> {
    if let Some(at) = names.iter().position(|n| same_name(n, name)) {
        return Err(if at < columns {
            format!("{name} is a column already. Give the calculated field a name of its own.")
        } else {
            format!("{name} is there twice in calculated_fields. Give one formula.")
        });
    }
    let lower = name.to_lowercase();
    let summary = SUMMARIES.iter().any(|(_, words)| {
        let words = words.to_lowercase();
        lower == words || lower.starts_with(&format!("{words} of "))
    });
    if summary {
        return Err(format!(
            "{name} is the name of a summary. Give the calculated field another, such as Profit."
        ));
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn read(texts: &[&str]) -> Result<Vec<Field>, String> {
        let columns = [("Branch", false), ("Sales", true), ("Cost", true)];
        let columns = columns.map(|(c, n)| (ColumnName::new(c).unwrap(), n));
        let texts: Vec<String> = texts.iter().map(|t| (*t).to_owned()).collect();
        read_fields(&texts, &columns)
    }

    #[test]
    fn fields_can_name_each_other_in_any_order() {
        let all = read(&["Margin = profit / Sales", " [Profit]=Sales - Cost "]).unwrap();
        let texts: Vec<&str> = all.iter().map(|f| f.text.as_str()).collect();
        assert_eq!(texts, ["Margin = profit / Sales", "Profit = Sales - Cost"]);
        let names: Vec<&str> = all[0].field.columns().iter().map(|c| c.as_str()).collect();
        assert_eq!(names, ["Sales", "Cost"]);
    }

    #[test]
    fn wrong_fields_are_refused_with_the_choices() {
        for (texts, said) in [
            (
                &["Profit = Sales - Costs"][..],
                "no column called Costs. Columns with numbers: Sales, Cost.",
            ),
            (&["P = Sales - Branch"], "Branch doesn't hold numbers"),
            (
                &["P = Net Sales - Cost"],
                "can't stand there. Columns with numbers: Sales, Cost.",
            ),
            (&["sales = Sales * 2"], "is a column already"),
            (&["P = Sales", "p = Cost"], "is there twice"),
            (&["Count = Sales"], "the name of a summary"),
            (&["Sum of Sales = Sales"], "the name of a summary"),
            (&["P = P + Sales"], "can't be worked out from itself"),
            (&["P = Q + Sales", "Q = P"], "P, Q: a calculated field"),
            (&["P = 2 + 2"], "name at least one column"),
        ] {
            let e = read(texts).unwrap_err();
            assert!(e.contains(said), "{texts:?}: {e}");
        }
    }
}
