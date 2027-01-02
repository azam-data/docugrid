//! Pivot tables by name (rule 1): the commands that the pivot table builder,
//! `dgd` and agents share. A pivot table is a named view on another table or
//! view; `pivot.rs` makes its steps. This finds the table and its columns,
//! those of linked tables too, and refuses with the valid choices.

use std::collections::BTreeSet;

use docugrid_ast::setting;
use docugrid_pipeline::sql::sql_names;
use docugrid_pipeline::{
    Aggregate, Arrange, Calculated, Cardinality, ColumnName, DataQueries, FieldOrder, GroupTotals,
    Id, Input as PipelineInput, JoinColumn, KeepItems, OrderBy, Pipeline, PivotFilter, PivotForm,
    PivotLayout, PivotSummary, ShowAs, SourceKind, Step, Value, is_iso_date, split_name,
};

use super::calc_ops::no_such;
use super::outline_ops::calc_columns;
use super::timeline::Copies;
use super::{Result, Session, table_label};
use crate::host::Host;
use crate::ipc::{PivotField, Request, Response};
use crate::pivot::{
    JOINT, SUMMARIES, Taken, Totals, as_shown, column_name, filter_step, free_name, key_column,
    label, read_format, show_words, summing_steps, values_or_count,
};

use crate::pivot_arrange::{
    Column, Grouping, Holds, KeptBy, are_months, compare_labels, grouping_in, read_condition,
    read_order, row_step,
};
use crate::pivot_calculated::read_fields;
use crate::pivot_look::{group_name, groups_in};

/// What a pivot table is to be; what is `None` stays as it is.
#[derive(Default, PartialEq)]
pub(super) struct PivotAsk {
    pub from: Option<String>,
    pub name: Option<String>,
    pub rows: Option<Vec<String>>,
    pub columns: Option<Vec<String>>,
    pub values: Option<Vec<String>>,
    pub filters: Option<Vec<PivotFilter>>,
    pub totals: Option<GroupTotals>,
    pub subtotals_on_top: Option<bool>,
    pub total_column: Option<bool>,
    pub formats: Option<Vec<String>>,
    pub form: Option<PivotForm>,
    pub repeat_labels: Option<bool>,
    pub blank_lines: Option<bool>,
    pub closed: Option<Vec<String>>,
    pub sort: Option<Vec<String>>,
    pub conditions: Option<Vec<String>>,
    pub calculated: Option<Vec<String>>,
}

impl PivotAsk {
    /// Whether it asks for another look in the report and nothing else.
    fn is_look_only(&self) -> bool {
        let look = Self {
            form: self.form,
            repeat_labels: self.repeat_labels,
            blank_lines: self.blank_lines,
            closed: self.closed.clone(),
            ..Self::default()
        };
        look != Self::default() && *self == look
    }
}

/// A column that a pivot table can use.
#[derive(Clone)]
struct Field {
    name: ColumnName,
    kind: String,
    /// Of a linked table: which, through which link, and its column there.
    linked: Option<Linked>,
    /// Another column whose values are put together: dates by month.
    group: Option<Grouping>,
    /// A calculated field of the pivot table, which only `values` can name.
    calculated: Option<Calculated>,
}

#[derive(Clone)]
struct Linked {
    table: String,
    link: Id,
    /// Read from the "one" side.
    reverse: bool,
    column: ColumnName,
}

/// What a field's labels go by, and whether the order is turned round.
type LabelOrder = (OrderBy, bool);

/// A link that a table can read another through.
struct Usable {
    link: Id,
    reverse: bool,
    other: Id,
    other_column: ColumnName,
}

fn is_number(kind: &str) -> bool {
    let kind = kind.to_uppercase();
    ["INT", "DOUBLE", "DECIMAL", "FLOAT", "NUMERIC", "REAL"]
        .iter()
        .any(|k| kind.contains(k))
}

fn shown(v: &Value) -> String {
    match v {
        Value::Null(()) => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Int(n) => n.to_string(),
        Value::Float(n) => n.to_string(),
        Value::Text(t) => t.clone(),
        Value::Date(d) => d.date.clone(),
    }
}

/// `id` and the views it is built on, nearest first.
fn built_on(q: &DataQueries, id: &Id) -> Vec<Id> {
    let mut out = Vec::new();
    let mut next = Some(id.clone());
    while let Some(id) = next.filter(|id| !out.contains(id)) {
        next = match q.pipeline(&id).map(|p| &p.input) {
            Some(PipelineInput::Pipeline(p)) => Some(p.clone()),
            _ => None,
        };
        out.push(id);
    }
    out
}

/// The links that a table with these `columns` can read through: those whose
/// "many" side is the table or what it is built on, and one-to-one links
/// from either side.
fn usable_links(q: &DataQueries, id: &Id, columns: &[String]) -> Vec<Usable> {
    let chain = built_on(q, id);
    let has = |c: &ColumnName| columns.iter().any(|x| x.eq_ignore_ascii_case(c.as_str()));
    let links = q.relationships.iter().filter_map(|r| {
        let reverse = !(chain.contains(&r.many) && has(&r.many_column));
        if reverse
            && !(r.kind == Cardinality::OneToOne && chain.contains(&r.one) && has(&r.one_column))
        {
            return None;
        }
        let (other, other_column) = if reverse {
            (&r.many, &r.many_column)
        } else {
            (&r.one, &r.one_column)
        };
        Some(Usable {
            link: r.id.clone(),
            reverse,
            other: other.clone(),
            other_column: other_column.clone(),
        })
    });
    links.collect()
}

/// The Related columns steps that bring in the linked fields in `used`: one
/// for each link, in the order in which they first come.
fn related_steps(used: &[&ColumnName], fields: &[Field]) -> Vec<Step> {
    let mut out: Vec<Step> = Vec::new();
    for name in used {
        let field = fields.iter().find(|f| f.name == **name);
        let Some(linked) = field.and_then(|f| f.linked.as_ref()) else {
            continue;
        };
        let new = JoinColumn {
            column: linked.column.clone(),
            alias: (*name).clone(),
        };
        let there = out.iter_mut().find_map(|s| match s {
            Step::Related {
                relationship,
                reverse,
                columns,
            } if *relationship == linked.link && *reverse == linked.reverse => Some(columns),
            _ => None,
        });
        match there {
            Some(columns) if columns.iter().any(|c| c.alias == **name) => {}
            Some(columns) => columns.push(new),
            None => out.push(Step::Related {
                relationship: linked.link.clone(),
                reverse: linked.reverse,
                columns: vec![new],
            }),
        }
    }
    out
}

fn find<'a>(fields: &'a [Field], name: &str) -> Result<&'a Field> {
    let lower = name.trim().to_lowercase();
    fields
        .iter()
        .find(|f| f.name.as_str().to_lowercase() == lower)
        .ok_or_else(|| {
            let names: Vec<String> = fields.iter().map(|f| f.name.to_string()).collect();
            no_such("column", name.trim(), "Columns here", &names)
        })
}

/// The same for a column that holds labels or that rows are left out by: a
/// calculated field has a value only for rows summed up.
fn find_column<'a>(fields: &'a [Field], name: &str) -> Result<&'a Field> {
    let found = find(fields, name)?;
    if found.calculated.is_some() {
        return Err(format!(
            "{} is a calculated field, which goes in values only. To keep some groups by it, \
             give conditions, as in \u{201c}Branch where {} > 0\u{201d}.",
            found.name, found.name
        ));
    }
    Ok(found)
}

/// The columns as conditions and groupings name them.
fn named(fields: &[Field]) -> Vec<Column> {
    let column = |f: &Field| (f.name.clone(), Holds::of(&f.kind));
    let own = fields.iter().filter(|f| f.calculated.is_none());
    own.map(column).collect()
}

/// Adds the calculated fields that `ask`, or the layout that it changes, has
/// to `fields`, and gives them as the layout keeps them. One of the layout
/// that can't be worked out any more is left out with a note.
fn add_calculated(
    ask: &PivotAsk,
    was: &PivotLayout,
    fields: &mut Vec<Field>,
    notes: &mut Vec<String>,
) -> Result<Vec<String>> {
    let columns: Vec<(ColumnName, bool)> = fields
        .iter()
        .map(|f| (f.name.clone(), is_number(&f.kind) || f.kind.is_empty()))
        .collect();
    let read = if let Some(texts) = &ask.calculated {
        read_fields(texts, &columns)?
    } else {
        let mut texts = was.calculated.clone();
        loop {
            match read_fields(&texts, &columns) {
                Ok(read) => break read,
                Err(e) => {
                    let named = |t: &String| e.starts_with(&format!("{}:", split_name(t).0));
                    let bad = texts.iter().position(named);
                    texts.remove(bad.unwrap_or(texts.len() - 1));
                    notes.push(format!("Left out a calculated field. {e}"));
                }
            }
        }
    };
    let gone = |v: &&PivotSummary| {
        v.function == Aggregate::Formula
            && !read.iter().any(|f| v.column.as_ref() == Some(f.name()))
    };
    if ask.calculated.is_some()
        && ask.values.is_none()
        && let Some(v) = was.values.iter().find(gone)
    {
        return Err(format!(
            "{} is in values, so its formula can't be taken out. Give values without it too.",
            v.column.as_ref().map_or("", ColumnName::as_str)
        ));
    }
    let mut texts = Vec::new();
    for f in read {
        fields.push(Field {
            name: f.name().clone(),
            kind: "DOUBLE".into(),
            linked: None,
            group: None,
            calculated: Some(f.field),
        });
        texts.push(f.text);
    }
    Ok(texts)
}

/// The columns of the source itself, which can be grouped.
fn ungrouped(fields: &[Field]) -> Vec<Column> {
    let own: Vec<Field> = fields
        .iter()
        .filter(|f| f.group.is_none() && f.calculated.is_none())
        .cloned()
        .collect();
    named(&own)
}

/// The name of the column that `text` means, where it groups another
/// ("Date by month") after adding that to `fields`.
fn group_field(text: &str, fields: &mut Vec<Field>) -> Result<String> {
    if find(fields, text).is_ok() {
        return Ok(text.to_owned());
    }
    match Grouping::read(text, &ungrouped(fields))? {
        Some(g) => add_grouping(g, fields),
        None => Ok(text.to_owned()),
    }
}

fn add_grouping(g: Grouping, fields: &mut Vec<Field>) -> Result<String> {
    let name = g.name()?;
    if find(fields, name.as_str()).is_err() {
        fields.push(Field {
            name: name.clone(),
            kind: g.kind().to_owned(),
            linked: None,
            group: Some(g),
            calculated: None,
        });
    }
    Ok(name.to_string())
}

/// Adds the groupings that `ask`, or the layout that it changes, names to
/// `fields`, and writes their names in `ask` as they are.
fn add_groupings(ask: &mut PivotAsk, was: &PivotLayout, fields: &mut Vec<Field>) -> Result<()> {
    for names in [&mut ask.rows, &mut ask.columns].into_iter().flatten() {
        for name in names {
            *name = group_field(name, fields)?;
        }
    }
    for f in ask.filters.iter_mut().flatten() {
        f.column = column_name(&group_field(f.column.as_str(), fields)?)?;
    }
    for text in ask.conditions.iter().flatten() {
        if let Some(g) = grouping_in(text, &ungrouped(fields))? {
            add_grouping(g, fields)?;
        }
    }
    // Those it had; one whose column is gone is left out with a note.
    let before = was.rows.iter().chain(&was.columns);
    for name in before.chain(was.filters.iter().map(|f| &f.column)) {
        let _ = group_field(name.as_str(), fields);
    }
    for text in &was.conditions {
        if let Ok(Some(g)) = grouping_in(text, &ungrouped(fields)) {
            add_grouping(g, fields)?;
        }
    }
    Ok(())
}

/// The ways to show values, in words, for a refusal.
const SHOW_CHOICES: &str = "share of grand total, share of row total, share of column total, \
    share of parent total, difference from Month = Jan, % difference from Month = Jan, rank, \
    rank smallest first, running total in Month";

/// Words that start how values are shown, after " as ".
const SHOW_STARTS: [&str; 7] = [
    "share ",
    "% ",
    "percent ",
    "difference ",
    "rank",
    "percentage ",
    "running total",
];

/// Reads a summary and how its values are shown: "Sum of Amount as share of
/// grand total", "Count as rank". A column's name can hold " as ", so a split
/// counts only where the words after it start a way to show values.
fn read_summary(text: &str, fields: &[Field]) -> Result<PivotSummary> {
    let text = text.trim();
    let lower = text.to_lowercase();
    let mut at = lower.len();
    while let Some(i) = lower[..at].rfind(" as ") {
        let rest = &lower[i + 4..];
        let whole = find(fields, text).is_ok();
        if !whole
            && text.is_char_boundary(i)
            && SHOW_STARTS.iter().any(|w| rest.trim_start().starts_with(w))
        {
            let mut summary = read_plain_summary(&text[..i], fields)?;
            let show = read_show(text[i + 4..].trim(), fields)?;
            check_show(&summary, &show, fields)?;
            summary.show = Some(show);
            return Ok(summary);
        }
        at = i;
    }
    read_plain_summary(text, fields)
}

/// Reads how values are shown.
fn read_show(text: &str, fields: &[Field]) -> Result<ShowAs> {
    let lower = text.to_lowercase();
    let refuse = || format!("{text} is no way to show values. Ways: {SHOW_CHOICES}.");
    for share in ["share of ", "% of ", "percent of ", "percentage of "] {
        if let Some(of) = lower.strip_prefix(share) {
            let of = of.trim();
            let of = of.strip_prefix("the ").unwrap_or(of);
            return Ok(match of.trim_end_matches(" total").trim() {
                "grand" | "total" => ShowAs::ShareOfGrandTotal,
                "row" => ShowAs::ShareOfRowTotal,
                "column" => ShowAs::ShareOfColumnTotal,
                "parent" => ShowAs::ShareOfParentTotal,
                _ => return Err(refuse()),
            });
        }
    }
    for (words, percent) in [
        ("difference from ", false),
        ("% difference from ", true),
        ("percent difference from ", true),
        ("percentage difference from ", true),
    ] {
        if lower.starts_with(words) {
            let rest = &text[words.len()..];
            let Some((field, item)) = rest.split_once('=') else {
                return Err(format!(
                    "{text}: name the field and its item, as in \u{201c}difference from Month = \
                     Jan\u{201d}."
                ));
            };
            let field = find(fields, field)?.name.clone();
            let item = item.trim();
            let item = item
                .strip_prefix(['\'', '"'])
                .and_then(|i| i.strip_suffix(['\'', '"']))
                .unwrap_or(item)
                .to_owned();
            if item.is_empty() {
                return Err(format!("{text}: give the item after =, as in Month = Jan."));
            }
            return Ok(if percent {
                ShowAs::PercentDifferenceFrom { field, item }
            } else {
                ShowAs::DifferenceFrom { field, item }
            });
        }
    }
    let along = "running total";
    if text
        .get(..along.len())
        .is_some_and(|t| t.eq_ignore_ascii_case(along))
    {
        let rest = text[along.len()..].trim_start();
        let Some(name) = rest
            .strip_prefix("in ")
            .or_else(|| rest.strip_prefix("In "))
        else {
            return Err(format!(
                "{text}: name the field that it goes along, as in \u{201c}running total in \
                 Month\u{201d}."
            ));
        };
        let field = find(fields, name)?.name.clone();
        return Ok(ShowAs::RunningTotal { field });
    }
    match lower.as_str() {
        "rank" | "rank largest first" => Ok(ShowAs::Rank {
            smallest_first: false,
        }),
        "rank smallest first" => Ok(ShowAs::Rank {
            smallest_first: true,
        }),
        _ => Err(refuse()),
    }
}

/// A share or a difference is worked out from numbers: a summary of a column
/// of text or dates can only be ranked. A running total adds up, which the
/// averages (or the largest, or the different values) of parts don't.
fn check_show(summary: &PivotSummary, show: &ShowAs, fields: &[Field]) -> Result<()> {
    let field = summary.column.as_ref();
    let field = field.and_then(|c| fields.iter().find(|f| f.name == *c));
    let formula = field.and_then(|f| f.calculated.as_ref());
    let adds_up = formula.map_or_else(|| summary.function.adds_up(), Calculated::adds_up);
    if matches!(show, ShowAs::RunningTotal { .. }) && !adds_up {
        return Err(format!(
            "{} can't be shown as a running total, because it doesn't add up. Use Sum or Count.",
            label(summary)
        ));
    }
    let counts = matches!(
        summary.function,
        Aggregate::Count | Aggregate::CountDistinct
    );
    let numbers = field.is_none_or(|f| is_number(&f.kind) || f.kind.is_empty());
    if counts || numbers || matches!(show, ShowAs::Rank { .. }) {
        return Ok(());
    }
    Err(format!(
        "{} doesn't hold numbers, so it can't be shown as {}. It can be shown as rank.",
        label(summary),
        show_words(show)
    ))
}

/// Reads "Sum of Amount", "Count" (of the rows), or only a column: its sum
/// when it holds numbers, else how many there are.
fn read_plain_summary(text: &str, fields: &[Field]) -> Result<PivotSummary> {
    let text = text.trim();
    let lower = text.to_lowercase();
    if lower == "count" {
        return Ok(PivotSummary {
            column: None,
            function: Aggregate::Count,
            format: None,
            show: None,
        });
    }
    let split = lower.find(" of ").map(|at| (&lower[..at], at + 4));
    let known = split.and_then(|(words, at)| {
        let named = SUMMARIES
            .iter()
            .find(|(_, w)| w.to_lowercase() == words.trim());
        named.map(|(function, _)| (*function, at))
    });
    let known = known.filter(|(_, at)| text.is_char_boundary(*at));
    let of = known.and_then(|(_, at)| find(fields, &text[at..]).ok());
    let alone = find(fields, text).ok().filter(|_| of.is_none());
    if let Some(field) = alone {
        let function = if field.calculated.is_some() {
            Aggregate::Formula
        } else if is_number(&field.kind) {
            Aggregate::Sum
        } else {
            Aggregate::Count
        };
        return Ok(PivotSummary {
            column: Some(field.name.clone()),
            function,
            format: None,
            show: None,
        });
    }
    let Some((function, at)) = known else {
        let words: Vec<&str> = SUMMARIES.iter().map(|(_, w)| *w).collect();
        let names: Vec<String> = fields.iter().map(|f| f.name.to_string()).collect();
        return Err(format!(
            "{text} is no summary here. Write one of {}, then \u{201c}of\u{201d} and a column, or \
             Count alone. Columns here: {}.",
            words.join(", "),
            names.join(", ")
        ));
    };
    let field = find(fields, &text[at..])?;
    if field.calculated.is_some() {
        if function != Aggregate::Sum {
            return Err(format!(
                "{text}: {0} is worked out from sums, so it has no other summary. Write {0}.",
                field.name
            ));
        }
        return read_plain_summary(field.name.as_str(), fields);
    }
    let any = matches!(
        function,
        Aggregate::Count
            | Aggregate::CountDistinct
            | Aggregate::Min
            | Aggregate::Max
            | Aggregate::First
            | Aggregate::Last
    );
    if !any && !is_number(&field.kind) {
        return Err(format!(
            "{text}: {} doesn't hold numbers. Use Count of {}.",
            field.name, field.name
        ));
    }
    Ok(PivotSummary {
        column: Some(field.name.clone()),
        function,
        format: None,
        show: None,
    })
}

impl<H: Host> Session<H> {
    /// Rule 7: the older data commands that ask for a Data view's ID take
    /// its name or SQL name too, as `add_pivot` does; this puts the ID in
    /// its place, and refuses a name that is no view's with the choices.
    pub(super) fn views_by_name(&self, mut req: Request) -> Result<Request> {
        let given: Vec<&mut String> = match &mut req {
            Request::DataUpdateView { view, .. } | Request::ChartFromView { view, .. } => {
                vec![view]
            }
            Request::DataAddView { input, .. } => vec![input],
            Request::DataAddRelationship { many, one, .. }
            | Request::DataCheckRelationship { many, one, .. } => vec![many, one],
            Request::DataSetSteps { pipeline, .. }
            | Request::DataStepsText { pipeline }
            | Request::DataSetStepsText { pipeline, .. }
            | Request::DataTidyStepsText { pipeline, .. }
            | Request::DataPreview { pipeline, .. }
            | Request::DataDistinct { pipeline, .. }
            | Request::DataJoinSummary { pipeline, .. }
            | Request::DataSummary { pipeline, .. }
            | Request::DataSendToCalc { pipeline, .. } => vec![pipeline],
            _ => return Ok(req),
        };
        let q = &self.doc.queries;
        for given in given {
            if q.pipelines.iter().any(|p| p.id.as_str() == given.as_str()) {
                continue;
            }
            let Some(id) = self.find_view(given) else {
                let names: Vec<String> = sql_names(q)
                    .into_iter()
                    .map(|(name, id)| format!("{name} ({})", id.as_str()))
                    .collect();
                return Err(no_such("Data view", given, "Data views here", &names));
            };
            id.as_str().clone_into(given);
        }
        Ok(req)
    }

    /// The view called `name`: by its name in the Data panel or in SQL, its
    /// ID, or the Calc table that it reads.
    fn find_view(&self, name: &str) -> Option<Id> {
        let q = &self.doc.queries;
        let name = name.trim();
        let lower = name.to_lowercase();
        let of_table = |p: &Pipeline| {
            let PipelineInput::Source(s) = &p.input else {
                return false;
            };
            matches!(q.source(s).map(|s| &s.kind), Some(SourceKind::CalcTable { table })
                if table.to_lowercase() == lower)
        };
        let all = || q.pipelines.iter();
        all()
            .find(|p| p.id.as_str() == name)
            .map(|p| p.id.clone())
            .or_else(|| {
                let sql = sql_names(q).into_iter();
                sql.filter(|(n, _)| *n == lower).map(|(_, id)| id).next()
            })
            .or_else(|| {
                all()
                    .find(|p| table_label(q, &p.id).to_lowercase() == lower)
                    .or_else(|| all().find(|p| of_table(p)))
                    .map(|p| p.id.clone())
            })
    }

    /// The same, for what a pivot table reads: a Calc table that the Data
    /// panel doesn't have yet becomes a source there.
    fn pivot_source(&mut self, name: &str) -> Result<Id> {
        if let Some(id) = self.find_view(name) {
            return Ok(id);
        }
        if let Some(table) = self.doc.calc.table(name.trim()).map(|t| t.name.clone()) {
            self.data_add_calc_source(&table)?;
            return self
                .find_view(&table)
                .ok_or_else(|| format!("{table} could not be read."));
        }
        Err(self.no_source(name))
    }

    /// Says that there is no table or view called `name`, and which there are.
    fn no_source(&self, name: &str) -> String {
        let q = &self.doc.queries;
        let mut names: Vec<String> = q.pipelines.iter().map(|p| table_label(q, &p.id)).collect();
        names.extend(self.doc.calc.tables().map(|t| t.name.clone()));
        no_such("table or view", name.trim(), "Here", &names)
    }

    /// The columns of a view and their types.
    fn view_columns(&mut self, id: &Id) -> Result<(Vec<String>, Vec<String>)> {
        match self.data_preview(id.as_str(), 0, 1, None)? {
            Response::Rows(r) => Ok((r.columns, r.types)),
            _ => Err("This source could not be read.".into()),
        }
    }

    /// The columns that a pivot table on `source` can use: its own, then
    /// those of the tables linked to it, with names that are free here.
    fn fields_of(&mut self, source: &Id) -> Result<Vec<Field>> {
        let (columns, types) = self.view_columns(source)?;
        let mut taken: Taken = columns.iter().map(|c| c.to_lowercase()).collect();
        let mut out = Vec::new();
        for (name, kind) in columns.iter().zip(types) {
            out.push(Field {
                name: column_name(name)?,
                kind,
                linked: None,
                group: None,
                calculated: None,
            });
        }
        for link in usable_links(&self.doc.queries, source, &columns) {
            let Ok((columns, types)) = self.view_columns(&link.other) else {
                continue;
            };
            let table = table_label(&self.doc.queries, &link.other);
            for (column, kind) in columns.into_iter().zip(types) {
                // The other table's key is the same as the column here.
                if column.eq_ignore_ascii_case(link.other_column.as_str()) {
                    continue;
                }
                let name = if taken.contains(&column.to_lowercase()) {
                    free_name(&format!("{table} {column}"), &mut taken)
                } else {
                    free_name(&column, &mut taken)
                };
                out.push(Field {
                    name: column_name(&name)?,
                    kind,
                    linked: Some(Linked {
                        table: table.clone(),
                        link: link.link.clone(),
                        reverse: link.reverse,
                        column: column_name(&column)?,
                    }),
                    group: None,
                    calculated: None,
                });
            }
        }
        Ok(out)
    }

    /// The columns to use and, when asked, the values in one of them.
    pub(super) fn pivot_fields(&mut self, from: &str, values_of: Option<&str>) -> Result<Response> {
        let Some(id) = self.find_view(from) else {
            // A Calc table that is no source yet: add_pivot makes it one.
            let table = self.doc.calc.table(from.trim());
            let table = table.ok_or_else(|| self.no_source(from))?;
            if values_of.is_some() {
                return self.on_trial(|s| {
                    s.pivot_source(from)?;
                    s.pivot_fields(from, values_of)
                });
            }
            let columns = calc_columns(&self.doc.calc, table);
            let field = |(name, kind): (String, &str)| PivotField {
                number: kind == "number",
                name,
                kind: kind.to_owned(),
                table: None,
            };
            return Ok(Response::PivotFields {
                fields: columns.into_iter().map(field).collect(),
                values: None,
                more: false,
            });
        };
        let fields = self.fields_of(&id)?;
        let (values, more) = match values_of {
            Some(column) => {
                // Those of a grouping too: "Date by month".
                let mut all = fields.clone();
                let column = group_field(column, &mut all)?;
                let column = find(&all, &column)?.name.clone();
                let before = self.source_steps(&id, &[&column], &all)?;
                let (values, more) = self.values_in(&id, &column, before)?;
                (Some(values), more)
            }
            None => (None, false),
        };
        Ok(Response::PivotFields {
            fields: fields.into_iter().map(PivotField::from).collect(),
            values,
            more,
        })
    }

    /// What `look` finds; the changes that it makes for that are taken back.
    fn on_trial<T>(&mut self, look: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        let mut found = None;
        let _: Result<()> = self.file_step("", Copies::NoCalc, |s| {
            found = Some(look(s));
            Err(String::new())
        });
        found.unwrap_or_else(|| Err("This source could not be read.".into()))
    }

    pub(super) fn add_pivot(&mut self, ask: PivotAsk) -> Result<Response> {
        let name = ask.name.as_deref().unwrap_or("").trim().to_owned();
        let label = format!("New pivot table {name}");
        self.file_step(label.trim_end(), Copies::NoCalc, |s| {
            let source = s.pivot_source(ask.from.as_deref().unwrap_or(""))?;
            let q = &s.doc.queries;
            let name = if name.is_empty() {
                let mut taken = q
                    .pipelines
                    .iter()
                    .map(|p| table_label(q, &p.id).to_lowercase());
                let mut taken: BTreeSet<String> = taken.by_ref().collect();
                free_name(&format!("Pivot of {}", table_label(q, &source)), &mut taken)
            } else {
                name
            };
            let id = s.next_data_id("view")?;
            s.put_pivot(&id, source, name, ask, PivotLayout::default())
        })
    }

    pub(super) fn change_pivot(&mut self, pivot: &str, ask: PivotAsk) -> Result<Response> {
        let id = self.find_view(pivot);
        let q = &self.doc.queries;
        let old = id
            .and_then(|id| q.pipeline(&id))
            .filter(|p| p.pivot.is_some());
        let Some(old) = old.cloned() else {
            let pivots = q.pipelines.iter().filter(|p| p.pivot.is_some());
            let names: Vec<String> = pivots.map(|p| table_label(q, &p.id)).collect();
            return Err(no_such(
                "pivot table",
                pivot.trim(),
                "Pivot tables here",
                &names,
            ));
        };
        let was = table_label(q, &old.id);
        self.file_step(&format!("Change {was}"), Copies::NoCalc, |s| {
            let source = match (&ask.from, &old.input) {
                (Some(from), _) => s.pivot_source(from)?,
                (None, PipelineInput::Pipeline(input)) => input.clone(),
                (None, PipelineInput::Source(_)) => {
                    return Err(format!("{was} reads no table. Give from."));
                }
            };
            if s.behind(&source).views.contains(&old.id) {
                return Err(format!(
                    "{} is made from {was}, so {was} can't read it.",
                    table_label(&s.doc.queries, &source)
                ));
            }
            let name = ask.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
            let name = name.map_or(was, str::to_owned);
            let layout = as_shown(&old.pivot.unwrap_or_default(), &old.steps);
            if ask.is_look_only() {
                return s.put_look(&old.id, &ask, layout);
            }
            s.put_pivot(&old.id, source, name, ask, layout)
        })
    }

    /// Changes how the report shows the pivot table `id`. Its steps and rows
    /// stay, so the data engine isn't asked.
    fn put_look(&mut self, id: &Id, ask: &PivotAsk, was: PivotLayout) -> Result<Response> {
        let mut fields: Vec<Field> = layout_columns(&was).map(plain_field).collect();
        fields.sort_by(|a, b| a.name.as_str().cmp(b.name.as_str()));
        fields.dedup_by(|a, b| a.name == b.name);
        let mut layout = read_layout(ask, was.clone(), &fields, &mut Vec::new())?;
        self.close_groups(id, ask, &was, &mut layout)?;
        (layout.sort, layout.conditions) = (was.sort, was.conditions);
        layout.calculated = was.calculated;
        let mut q = self.doc.queries.clone();
        if let Some(p) = q.pipelines.iter_mut().find(|p| p.id == *id) {
            p.pivot = Some(layout);
        }
        self.set_queries(q)?;
        let q = &self.doc.queries;
        let steps = q.pipeline(id).map_or(&[][..], |p| &p.steps);
        let (columns, total_columns) = made_columns(steps);
        let sql = sql_names(q).into_iter().find(|(_, view)| view == id);
        let notes = if self.doc.calc.tables().any(|t| filled_by(t, id)) {
            Vec::new()
        } else {
            vec!["The report shows this once data_send_to_calc has made a Calc table of it.".into()]
        };
        Ok(Response::PivotTable {
            view: id.to_string(),
            name: table_label(q, id),
            sql_name: sql.map(|(name, _)| name).unwrap_or_default(),
            columns,
            total_columns,
            notes,
        })
    }

    /// The groups of the pivot table `view` that is laid out as `layout`, as
    /// its Calc table has them: their paths.
    pub(super) fn pivot_groups(&self, view: &Id, layout: &PivotLayout) -> Option<Vec<Vec<String>>> {
        let calc = &self.doc.calc;
        let mut made = calc.tables().filter(|t| filled_by(t, view));
        made.find_map(|t| groups_in(calc, t, layout))
            .map(|groups| groups.into_iter().map(|(path, _)| path).collect())
    }

    /// Puts the groups that `ask` names in `layout.closed`.
    fn close_groups(
        &self,
        view: &Id,
        ask: &PivotAsk,
        was: &PivotLayout,
        layout: &mut PivotLayout,
    ) -> Result<()> {
        let Some(asked) = &ask.closed else {
            return Ok(());
        };
        if asked.is_empty() {
            layout.closed.clear();
            return Ok(());
        }
        if layout.totals != GroupTotals::Subtotals || layout.rows.len() < 2 {
            return Err(
                "A closed group shows only its subtotal. Give totals: subtotals, and two or \
                 more columns in rows."
                    .into(),
            );
        }
        if layout.rows != was.rows {
            return Err("Other rows make other groups. Change rows first, then closed.".into());
        }
        let groups = self.pivot_groups(view, was).ok_or(
            "No Calc table shows its groups yet. Use data_send_to_calc or refresh_all first.",
        )?;
        let mut closed: Vec<Vec<String>> = Vec::new();
        for name in asked {
            let is =
                |path: &&Vec<String>| group_name(path).to_lowercase() == name.trim().to_lowercase();
            // One that is closed stays so when its rows are gone for now.
            let path = groups
                .iter()
                .find(is)
                .or_else(|| was.closed.iter().find(is));
            let Some(path) = path else {
                let names: Vec<String> = groups.iter().map(|g| group_name(g)).collect();
                return Err(no_such("group", name.trim(), "Groups here", &names));
            };
            if !closed.contains(path) {
                closed.push(path.clone());
            }
        }
        layout.closed = closed;
        Ok(())
    }

    /// Makes the view `id` the pivot table that `ask` says, or changes it;
    /// what `ask` leaves out is as in `was`.
    fn put_pivot(
        &mut self,
        id: &Id,
        source: Id,
        name: String,
        mut ask: PivotAsk,
        was: PivotLayout,
    ) -> Result<Response> {
        let mut fields = self.fields_of(&source)?;
        let mut notes = Vec::new();
        let calculated = add_calculated(&ask, &was, &mut fields, &mut notes)?;
        add_groupings(&mut ask, &was, &mut fields)?;
        let (ask, fields) = (&ask, fields);
        let old = was.clone();
        let mut layout = read_layout(ask, was, &fields, &mut notes)?;
        self.close_groups(id, ask, &old, &mut layout)?;
        layout.calculated = calculated;
        let formulas: Vec<Calculated> =
            fields.iter().filter_map(|f| f.calculated.clone()).collect();
        if ask.calculated.is_some() {
            // One that another formula names is there for that.
            let used = |n: &ColumnName| {
                let name = n.as_str().to_lowercase();
                let others = layout.calculated.iter().filter_map(|t| split_name(t).1);
                layout.values.iter().any(|v| v.column.as_ref() == Some(n))
                    || others.into_iter().any(|t| t.to_lowercase().contains(&name))
            };
            let hidden = formulas.iter().map(|f| &f.name).filter(|n| !used(n));
            let hidden: Vec<&str> = hidden.map(ColumnName::as_str).collect();
            if !hidden.is_empty() {
                notes.push(format!(
                    "Not shown yet: {}. Name it in values to show it.",
                    hidden.join(", ")
                ));
            }
        }
        let names = layout.rows.iter().chain(&layout.columns);
        let names = names.chain(layout.filters.iter().map(|f| &f.column));
        // A formula reads its own columns, of linked tables too.
        let summed = layout.values.iter().filter_map(|v| v.column.as_ref());
        let summed = summed.flat_map(|c| match formulas.iter().find(|f| f.name == *c) {
            Some(f) => f.columns(),
            None => vec![c],
        });
        let used: Vec<&ColumnName> = names.chain(summed).collect();
        // What only a condition names is read too.
        let conditions = layout
            .conditions
            .iter()
            .map(|c| {
                read_condition(
                    c,
                    &named(&fields),
                    &layout.rows,
                    &values_or_count(&layout.values),
                )
            })
            .collect::<Result<Vec<_>>>()?;
        let tested = conditions.iter().filter_map(|c| match &c.what {
            KeptBy::Rows { column, .. } => Some(column),
            KeptBy::Summary { .. } => None,
        });
        let used: Vec<&ColumnName> = used.into_iter().chain(tested).collect();
        // Linked tables' fields first, so every later step can read them.
        let mut steps = self.source_steps(&source, &used, &fields)?;
        for c in &conditions {
            if let KeptBy::Rows { column, test } = &c.what {
                let holds = Holds::of(&find(&fields, column.as_str())?.kind);
                steps.push(row_step(column, holds, test));
            }
        }
        for f in &mut layout.filters {
            self.check_filter(&source, f, &fields)?;
            steps.extend(filter_step(f));
        }
        // An item compared with is one of the field's values, as it has it.
        for i in 0..layout.values.len() {
            let Some((field, item)) = layout.values[i].show.as_ref().and_then(ShowAs::compared)
            else {
                continue;
            };
            if !layout.rows.contains(field) {
                continue; // a column field's items are checked below
            }
            let (field, item) = (field.clone(), item.to_owned());
            let (there, more) = self.values_in(&source, &field, steps.clone())?;
            let there: Vec<String> = there.iter().map(shown).collect();
            set_item(&mut layout.values[i], &field, &item, &there, more)?;
        }
        let mut values = values_or_count(&layout.values);
        let totals = Totals::from(&layout);
        let (arrange, across) = self.arrangement(&source, &layout, &conditions, &fields, &steps)?;
        if conditions
            .iter()
            .any(|c| matches!(c.what, KeptBy::Summary { .. }))
            && (totals.rows != GroupTotals::None && !layout.rows.is_empty())
        {
            notes.push("Total rows still count everything, also what is left out.".into());
        }
        let summed = if layout.columns.is_empty() {
            summing_steps(&layout.rows, None, &values, totals, arrange, &formulas)?
        } else {
            let all: Vec<String> = fields.iter().map(|f| f.name.to_string()).collect();
            let key = key_column(&layout.columns, &all, &mut steps)?;
            let (found, more) = self.values_in(&source, &key, steps.clone())?;
            if found.is_empty() {
                return Err("No rows are left to make columns from.".into());
            }
            if more {
                notes.push(format!(
                    "Only the first {} values become columns.",
                    found.len()
                ));
            }
            let mut found: Vec<(String, Value)> =
                found.into_iter().map(|v| (shown(&v), v)).collect();
            if across.iter().any(|o| *o != (OrderBy::Label, false)) {
                let parts = |name: &str| -> Vec<String> {
                    if across.len() == 1 {
                        vec![name.to_owned()]
                    } else {
                        name.split(JOINT).map(str::to_owned).collect()
                    }
                };
                found.sort_by(|(a, _), (b, _)| {
                    let (a, b) = (parts(a), parts(b));
                    let each = a.iter().zip(&b).zip(&across);
                    let mut each =
                        each.map(|((a, b), (by, last))| compare_labels(a, b, *by, *last));
                    each.find(|o| o.is_ne())
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
            }
            let there: Vec<String> = found.iter().map(|(t, _)| t.clone()).collect();
            for v in &mut layout.values {
                let Some((field, item)) = v.show.as_ref().and_then(ShowAs::compared) else {
                    continue;
                };
                if layout.columns.contains(field) {
                    let (field, item) = (field.clone(), item.to_owned());
                    // Only the values that became columns can be compared with.
                    set_item(v, &field, &item, &there, false)?;
                }
            }
            values = values_or_count(&layout.values);
            summing_steps(
                &layout.rows,
                Some((key, &found)),
                &values,
                totals,
                arrange,
                &formulas,
            )?
        };
        steps.extend(summed.steps);
        let mut q = self.doc.queries.clone();
        let new = Pipeline {
            id: id.clone(),
            input: PipelineInput::Pipeline(source),
            steps,
            off: Vec::new(),
            name: Some(name.chars().filter(|c| !c.is_control()).collect()),
            pivot: Some(layout),
        };
        match q.pipelines.iter_mut().find(|p| p.id == *id) {
            Some(old) => *old = new,
            None => q.pipelines.push(new),
        }
        self.set_queries(q)?;
        // A chart that no longer fits keeps its last values.
        notes.extend(self.refresh_view_charts(|v| v == id.as_str()));
        let q = &self.doc.queries;
        let sql = sql_names(q).into_iter().find(|(_, view)| view == id);
        Ok(Response::PivotTable {
            view: id.to_string(),
            name: table_label(q, id),
            sql_name: sql.map(|(name, _)| name).unwrap_or_default(),
            columns: summed.columns,
            total_columns: summed.total_columns,
            notes,
        })
    }

    /// The steps that bring in what `used` names and the source doesn't have:
    /// linked tables' columns, then the groupings.
    fn source_steps(
        &mut self,
        source: &Id,
        used: &[&ColumnName],
        fields: &[Field],
    ) -> Result<Vec<Step>> {
        let mut groups: Vec<&Grouping> = Vec::new();
        for name in used {
            let field = fields.iter().find(|f| f.name == **name);
            if let Some(g) = field.and_then(|f| f.group.as_ref())
                && !groups.contains(&g)
            {
                groups.push(g);
            }
        }
        let all: Vec<&ColumnName> = used
            .iter()
            .copied()
            .chain(groups.iter().map(|g| &g.column))
            .collect();
        let mut steps = related_steps(&all, fields);
        for g in groups {
            let of = find(fields, g.column.as_str())?;
            if g.of_dates() && Holds::of(&of.kind) == Holds::Text {
                let linked = related_steps(&[&g.column], fields);
                let (there, _) = self.values_in(source, &g.column, linked)?;
                let dated = |v: &Value| shown(v).get(..10).is_some_and(is_iso_date);
                if !there.is_empty() && !there.iter().any(dated) {
                    return Err(format!(
                        "{} holds text, not dates such as 2026-01-31, so it can't be grouped as {}. \
                         Values there: {}.",
                        g.column,
                        g.name()?,
                        there
                            .iter()
                            .take(5)
                            .map(shown)
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
            }
            steps.push(g.step()?);
        }
        Ok(steps)
    }

    /// The order of the rows and which are kept, for the step that sums them
    /// up, and the order of each field in columns (and whether it is turned
    /// round). Names of months go by the calendar. `steps` come before.
    fn arrangement(
        &mut self,
        source: &Id,
        layout: &PivotLayout,
        conditions: &[crate::pivot_arrange::Kept],
        fields: &[Field],
        steps: &[Step],
    ) -> Result<(Option<Arrange>, Vec<LabelOrder>)> {
        let values = values_or_count(&layout.values);
        let asked = layout
            .sort
            .iter()
            .map(|t| read_order(t, &layout.rows, &layout.columns, &values))
            .collect::<Result<Vec<_>>>()?;
        let mut arrange = Arrange::default();
        let mut across = Vec::new();
        for (i, name) in layout.rows.iter().chain(&layout.columns).enumerate() {
            let in_rows = i < layout.rows.len();
            let field = find(fields, name.as_str())?;
            let order = asked.iter().find(|o| o.field == *name);
            let descending = order.is_some_and(|o| o.descending);
            let by = if let Some(n) = order.and_then(|o| o.summary) {
                OrderBy::Summary(n)
            } else if let Some(g) = &field.group {
                g.order()
            } else if Holds::of(&field.kind) == Holds::Text {
                let (there, _) = self.values_in(source, name, steps.to_vec())?;
                let there: Vec<String> = there.iter().map(shown).collect();
                if are_months(there.iter().map(String::as_str)) {
                    OrderBy::Calendar
                } else {
                    OrderBy::Label
                }
            } else {
                OrderBy::Label
            };
            if !in_rows {
                across.push((by, descending));
                continue;
            }
            // A Group step with totals puts numbers in order as text, 10
            // before 9, unless it is told otherwise.
            let numbers = Holds::of(&field.kind) == Holds::Numbers
                && layout.totals != GroupTotals::None
                && layout.columns.is_empty();
            if by != OrderBy::Label || descending || numbers {
                arrange.order.push(FieldOrder {
                    field: name.clone(),
                    by,
                    descending,
                });
            }
        }
        for c in conditions {
            if let KeptBy::Summary {
                field,
                summary,
                test,
            } = &c.what
            {
                arrange.keep.push(KeepItems {
                    field: field.clone(),
                    summary: *summary,
                    test: test.clone(),
                });
            }
        }
        Ok(((!arrange.is_empty()).then_some(arrange), across))
    }

    /// The values in a column, at most 50, and whether there are more.
    fn values_in(
        &mut self,
        view: &Id,
        column: &ColumnName,
        before: Vec<Step>,
    ) -> Result<(Vec<Value>, bool)> {
        match self.data_distinct(view.as_str(), column.as_str(), None, before)? {
            Response::Values { values, more } => Ok((values, more)),
            _ => Err("Could not list the values.".into()),
        }
    }

    /// Sees to it that a filter keeps something that is there: a setting, or
    /// values, each as the column has it (2025 the number, not the text).
    fn check_filter(&mut self, source: &Id, f: &mut PivotFilter, fields: &[Field]) -> Result<()> {
        if let Some(name) = &f.setting {
            let settings = &self.doc.document().settings;
            let Some(found) = setting(settings, name.as_str()) else {
                let names: Vec<String> = settings.iter().map(|s| s.name.to_string()).collect();
                return Err(no_such("setting", name.as_str(), "Settings here", &names));
            };
            if !f.keep.is_empty() {
                return Err(format!("Give keep or setting for {}, not both.", f.column));
            }
            f.setting = Some(column_name(&found.name.to_string())?);
            return Ok(());
        }
        if f.keep.is_empty() {
            return Ok(());
        }
        let (there, more) = {
            let before = self.source_steps(source, &[&f.column], fields)?;
            self.values_in(source, &f.column, before)?
        };
        for v in &mut f.keep {
            if let Some(same) = there.iter().find(|t| shown(t) == shown(v)) {
                *v = same.clone();
            } else if !more {
                let names: Vec<String> = there.iter().map(shown).collect();
                let kind = format!("value of {}", f.column);
                return Err(no_such(&kind, &shown(v), "Values there", &names));
            }
        }
        if !more && there.iter().all(|t| f.keep.contains(t)) {
            f.keep.clear(); // it keeps all
        }
        Ok(())
    }
}

/// Puts the item compared with as `field` has it; refuses one that isn't
/// there, unless there are more values than were listed.
fn set_item(
    v: &mut PivotSummary,
    field: &ColumnName,
    item: &str,
    there: &[String],
    more: bool,
) -> Result<()> {
    let found = there.iter().find(|t| t.as_str() == item).or_else(|| {
        there
            .iter()
            .find(|t| t.to_lowercase() == item.to_lowercase())
    });
    let item = match found {
        Some(t) => t.clone(),
        None if more => item.to_owned(),
        None => {
            return Err(no_such(
                &format!("item of {field}"),
                item,
                "Items there",
                there,
            ));
        }
    };
    if let Some(
        ShowAs::DifferenceFrom { item: at, .. } | ShowAs::PercentDifferenceFrom { item: at, .. },
    ) = &mut v.show
    {
        *at = item;
    }
    Ok(())
}

/// A column that is there, and no more known of it.
fn plain_field(name: &ColumnName) -> Field {
    Field {
        name: name.clone(),
        kind: String::new(),
        linked: None,
        group: None,
        calculated: None,
    }
}

/// Whether the view `id` fills the Calc table `t`.
fn filled_by(t: &docugrid_calc::TableGeometry, id: &Id) -> bool {
    t.source.as_deref() == Some(id.as_str())
}

/// The columns that a layout names.
fn layout_columns(l: &PivotLayout) -> impl Iterator<Item = &ColumnName> {
    let labels = l.rows.iter().chain(&l.columns);
    labels
        .chain(l.filters.iter().map(|f| &f.column))
        .chain(l.values.iter().filter_map(|v| v.column.as_ref()))
}

/// The columns that a pivot table's steps give, and the Total columns.
fn made_columns(steps: &[Step]) -> (Vec<String>, Vec<String>) {
    let text = |names: Vec<&ColumnName>| names.into_iter().map(ColumnName::to_string).collect();
    for s in steps.iter().rev() {
        match s {
            Step::Group { by, aggregates, .. } => {
                let all = by.iter().chain(aggregates.iter().map(|a| &a.name));
                return (text(all.collect()), Vec::new());
            }
            Step::Pivot {
                rows,
                values,
                measures,
                total_names,
                ..
            } => {
                let mut all: Vec<&ColumnName> = rows.iter().collect();
                all.extend(values.iter().map(|v| &v.alias));
                all.extend(total_names.first());
                for (i, m) in measures.iter().enumerate() {
                    all.extend(&m.names);
                    all.extend(total_names.get(i + 1));
                }
                return (text(all), text(total_names.iter().collect()));
            }
            _ => {}
        }
    }
    (Vec::new(), Vec::new())
}

/// Gives the summaries the number formats asked for, each as "Sum of Amount:
/// thousands"; the others have none.
fn set_formats(values: &mut [PivotSummary], formats: &[String]) -> Result<()> {
    for v in values.iter_mut() {
        v.format = None;
    }
    for text in formats {
        let text = text.trim();
        // The longest name that fits: a column's name can hold a colon.
        let fits = |name: &String| {
            let rest = text.get(name.len()..)?.trim_start().strip_prefix(':')?;
            let same = text[..name.len()].to_lowercase() == name.to_lowercase();
            same.then(|| (name.clone(), rest))
        };
        let names: Vec<String> = values.iter().map(label).collect();
        let found = names.iter().filter_map(fits);
        let Some((name, format)) = found.max_by_key(|(name, _)| name.len()) else {
            let asked = text.split(':').next().unwrap_or("").trim();
            return Err(format!(
                "{} Write its name, a colon and the format, as in \u{201c}{}: thousands\u{201d}.",
                no_such("value", asked, "Values here", &names),
                names.first().map_or("Sum of Amount", String::as_str)
            ));
        };
        let format = read_format(format)?;
        for v in values.iter_mut().filter(|v| label(v) == name) {
            v.format = Some(format.clone());
        }
    }
    Ok(())
}

/// The layout asked for, with the names as the columns have them. A column
/// that a saved layout has and the source no longer has is left out, with a
/// note.
fn read_layout(
    ask: &PivotAsk,
    was: PivotLayout,
    fields: &[Field],
    notes: &mut Vec<String>,
) -> Result<PivotLayout> {
    let before = was.rows.clone();
    let named_fields = named(fields);
    let mut gone: Vec<String> = Vec::new();
    let mut there = |c: &ColumnName| {
        let found = find(fields, c.as_str()).is_ok();
        if !found && !gone.contains(&c.to_string()) {
            gone.push(c.to_string());
        }
        found
    };
    let by_name = |names: &Vec<String>| -> Result<Vec<ColumnName>> {
        names
            .iter()
            .map(|n| Ok(find_column(fields, n)?.name.clone()))
            .collect()
    };
    let rows = match &ask.rows {
        Some(rows) => by_name(rows)?,
        None => was.rows.into_iter().filter(&mut there).collect(),
    };
    let columns = match &ask.columns {
        Some(columns) => by_name(columns)?,
        None => was.columns.into_iter().filter(&mut there).collect(),
    };
    let mut values: Vec<PivotSummary> = match &ask.values {
        Some(values) => {
            let mut read = values
                .iter()
                .map(|v| read_summary(v, fields))
                .collect::<Result<Vec<_>>>()?;
            // A summary that stays keeps its number format.
            for v in &mut read {
                let same = |w: &&PivotSummary| {
                    w.function == v.function && w.column == v.column && w.show == v.show
                };
                v.format = was.values.iter().find(same).and_then(|w| w.format.clone());
            }
            read
        }
        None => {
            let kept = was.values.into_iter();
            kept.filter(|v| v.column.as_ref().is_none_or(&mut there))
                .collect()
        }
    };
    let filters = match &ask.filters {
        Some(filters) => filters
            .iter()
            .map(|f| {
                Ok(PivotFilter {
                    column: find_column(fields, f.column.as_str())?.name.clone(),
                    ..f.clone()
                })
            })
            .collect::<Result<_>>()?,
        None => was
            .filters
            .into_iter()
            .filter(|f| there(&f.column))
            .collect(),
    };
    if let Some(formats) = &ask.formats {
        if values.is_empty() && !formats.is_empty() {
            values = values_or_count(&values);
        }
        set_formats(&mut values, formats)?;
    }
    let totals = ask.totals.unwrap_or(was.totals);
    if ask.subtotals_on_top == Some(true) && totals != GroupTotals::Subtotals {
        return Err("There are no subtotals to put on top. Give totals: subtotals.".into());
    }
    if ask.total_column == Some(true) && columns.is_empty() {
        return Err("A Total column needs columns. Name at least one column in columns.".into());
    }
    let subtotals = totals == GroupTotals::Subtotals;
    let groups = rows.len() > 1;
    if ask.blank_lines == Some(true) && !groups {
        return Err(
            "A blank line comes after each group, and groups need two columns in rows.".into(),
        );
    }
    let form = ask.form.unwrap_or(was.form);
    if ask.repeat_labels == Some(true) && form == PivotForm::Compact {
        return Err(
            "The compact form has all labels in one column, so none repeats. Forms with \
             repeated labels: outline, tabular."
                .into(),
        );
    }
    let counted = values_or_count(&values);
    let mut left = Vec::new();
    let mut reread = |asked: &Option<Vec<String>>,
                      was: &[String],
                      read: &dyn Fn(&str) -> Result<String>|
     -> Result<Vec<String>> {
        let mut out: Vec<String> = Vec::new();
        for text in asked.as_deref().unwrap_or(was) {
            match read(text) {
                Ok(text) if out.contains(&text) => {}
                Ok(text) => out.push(text),
                Err(e) if asked.is_some() => return Err(e),
                // What it was about is gone from the pivot table.
                Err(_) => left.push(text.clone()),
            }
        }
        Ok(out)
    };
    let sort = reread(&ask.sort, &was.sort, &|t| {
        Ok(read_order(t, &rows, &columns, &counted)?.text)
    })?;
    let conditions = reread(&ask.conditions, &was.conditions, &|t| {
        Ok(read_condition(t, &named_fields, &rows, &counted)?.text)
    })?;
    if !left.is_empty() {
        notes.push(format!(
            "No longer used, as the pivot table has no such field or value now: {}.",
            left.join("; ")
        ));
    }
    let ordered: Vec<ColumnName> = sort
        .iter()
        .map(|t| Ok(read_order(t, &rows, &columns, &counted)?.field))
        .collect::<Result<_>>()?;
    let twice = ordered.iter().enumerate();
    if let Some((_, c)) = twice.into_iter().find(|(i, c)| ordered[..*i].contains(c)) {
        return Err(format!(
            "{c} is put in order twice in sort. Give one order."
        ));
    }
    // Other rows make other groups.
    let same_groups = subtotals && groups && rows == before;
    let layout = PivotLayout {
        form,
        labels_once: ask.repeat_labels.map_or(was.labels_once, |r| !r),
        blank_lines: ask.blank_lines.unwrap_or(was.blank_lines) && groups,
        closed: if same_groups { was.closed } else { Vec::new() },
        sort,
        conditions,
        // Put in by `put_pivot` and `put_look`.
        calculated: Vec::new(),
        filters,
        rows,
        total_column: ask.total_column.unwrap_or(was.total_column) && !columns.is_empty(),
        columns,
        values,
        totals,
        subtotals_on_top: ask.subtotals_on_top.unwrap_or(was.subtotals_on_top) && subtotals,
    };
    if !gone.is_empty() {
        notes.push(format!(
            "The source no longer has {}, so {} left out.",
            gone.join(", "),
            if gone.len() == 1 {
                "it was"
            } else {
                "they were"
            }
        ));
    }
    if layout.rows.is_empty() && layout.columns.is_empty() && layout.values.is_empty() {
        return Err("Name at least one column in rows, columns or values.".into());
    }
    let both: Vec<&ColumnName> = layout.rows.iter().chain(&layout.columns).collect();
    let twice = both
        .iter()
        .enumerate()
        .find(|(i, c)| both[..*i].contains(c));
    if let Some((_, c)) = twice {
        return Err(format!(
            "{c} is there twice. A column is in rows or in columns, once."
        ));
    }
    for v in &layout.values {
        let Some((show, field)) = v.show.as_ref().and_then(|s| Some((s, s.field()?))) else {
            continue;
        };
        let across = layout.columns.contains(field);
        if !layout.rows.contains(field) && !across {
            let does = if show.compared().is_some() {
                "compares items of"
            } else {
                "goes along"
            };
            return Err(format!(
                "{} {does} {field}, which is in neither rows nor columns. Put {field} \
                 there, or give values again.",
                label(v)
            ));
        }
        if across && layout.columns.len() > 1 {
            return Err(format!(
                "{}: with more than one column in columns, name a column in rows.",
                label(v)
            ));
        }
    }
    Ok(layout)
}

impl From<Field> for PivotField {
    fn from(f: Field) -> Self {
        Self {
            number: is_number(&f.kind),
            name: f.name.to_string(),
            kind: f.kind,
            table: f.linked.map(|l| l.table),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::pivot::column_formats;

    fn fields() -> Vec<Field> {
        let field = |name: &str, kind: &str| Field {
            name: column_name(name).unwrap(),
            kind: kind.into(),
            linked: None,
            group: None,
            calculated: None,
        };
        let mut all = vec![
            field("Branch", "VARCHAR"),
            field("Month", "VARCHAR"),
            field("Amount", "DOUBLE"),
            field("Rate of return", "DECIMAL(9,2)"),
            field("Sum of Rates", "DOUBLE"),
        ];
        all.push(Field {
            linked: Some(Linked {
                table: "Regions".into(),
                link: Id::new("link1").unwrap(),
                reverse: false,
                column: column_name("Name").unwrap(),
            }),
            ..field("Region", "VARCHAR")
        });
        all
    }

    fn names(all: &[&str]) -> Option<Vec<String>> {
        Some(all.iter().map(|s| (*s).to_owned()).collect())
    }

    #[test]
    fn how_values_are_shown_is_read_after_as_and_written_back() {
        let shown = |t: &str| read_summary(t, &fields()).map(|v| (label(&v), v.show));
        for (text, name) in [
            (
                "Sum of Amount as share of grand total",
                "Sum of Amount as share of grand total",
            ),
            (
                "sum of amount AS % of total",
                "Sum of Amount as share of grand total",
            ),
            (
                "Amount as share of the row total",
                "Sum of Amount as share of row total",
            ),
            ("Count as share of column", "Count as share of column total"),
            (
                "Sum of Amount as share of parent total",
                "Sum of Amount as share of parent total",
            ),
            (
                "Sum of Amount as difference from Month = 'Jan'",
                "Sum of Amount as difference from Month = Jan",
            ),
            (
                "Sum of Amount as % difference from month = Jan",
                "Sum of Amount as % difference from Month = Jan",
            ),
            ("Max of Amount as rank", "Max of Amount as rank"),
            (
                "Count of Branch as rank smallest first",
                "Count of Branch as rank smallest first",
            ),
            (
                "count as Running total in month",
                "Count as running total in Month",
            ),
            // Text can be ranked.
            ("Max of Branch as rank", "Max of Branch as rank"),
        ] {
            let (label, show) = shown(text).unwrap();
            assert_eq!(label, name, "{text}");
            assert!(show.is_some(), "{text}");
            assert_eq!(shown(&label).unwrap().0, label, "read back: {label}");
        }
        // A name of its own, with "as" in it, is still a column.
        let (label, show) = shown("Sum of Rate of return").unwrap();
        assert_eq!((label.as_str(), show), ("Sum of Rate of return", None));
        for (text, said) in [
            (
                "Sum of Amount as share of nothing",
                "Ways: share of grand total",
            ),
            (
                "Sum of Amount as difference from Month",
                "name the field and its item",
            ),
            (
                "Sum of Amount as difference from Year = 2024",
                "No column called Year",
            ),
            (
                "Sum of Amount as rank backwards",
                "is no way to show values",
            ),
            (
                "Max of Branch as share of grand total",
                "can be shown as rank",
            ),
        ] {
            let e = shown(text).unwrap_err();
            assert!(e.contains(said), "{text}: {e}");
        }
    }

    #[test]
    fn a_difference_compares_with_a_field_of_the_pivot() {
        let ask = PivotAsk {
            rows: names(&["Branch"]),
            values: names(&["Sum of Amount as difference from Month = Jan"]),
            ..PivotAsk::default()
        };
        let e = read(&ask, &PivotLayout::default()).unwrap_err();
        assert!(e.contains("in neither rows nor columns"), "{e}");
        let ask = PivotAsk {
            rows: names(&["Branch"]),
            columns: names(&["Month", "Region"]),
            ..ask
        };
        let e = read(&ask, &PivotLayout::default()).unwrap_err();
        assert!(e.contains("name a column in rows"), "{e}");
        let ask = PivotAsk {
            columns: names(&["Month"]),
            formats: names(&["Sum of Amount as difference from Month = Jan: 0.0"]),
            ..ask
        };
        let made = read(&ask, &PivotLayout::default()).unwrap();
        assert_eq!(made.values[0].format.as_deref(), Some("0.0"));
    }

    #[test]
    fn a_summary_is_read_as_people_write_it() {
        let read = |t: &str| {
            let v = read_summary(t, &fields())?;
            Ok::<_, String>((v.function, v.column.map(|c| c.to_string())))
        };
        for (text, function, column) in [
            ("Sum of Amount", Aggregate::Sum, Some("Amount")),
            ("average of amount", Aggregate::Average, Some("Amount")),
            (
                "Distinct count of Branch",
                Aggregate::CountDistinct,
                Some("Branch"),
            ),
            ("Amount", Aggregate::Sum, Some("Amount")),
            ("branch", Aggregate::Count, Some("Branch")),
            ("Rate of return", Aggregate::Sum, Some("Rate of return")),
            (
                "Max of Rate of return",
                Aggregate::Max,
                Some("Rate of return"),
            ),
            ("Count", Aggregate::Count, None),
            (
                "standard deviation of Amount",
                Aggregate::StandardDeviation,
                Some("Amount"),
            ),
            ("Variance of Amount", Aggregate::Variance, Some("Amount")),
            ("Product of Amount", Aggregate::Product, Some("Amount")),
            ("first of Branch", Aggregate::First, Some("Branch")),
            ("Last of Amount", Aggregate::Last, Some("Amount")),
            // Made by another pivot table.
            ("Sum of Rates", Aggregate::Sum, Some("Sum of Rates")),
            ("Max of Sum of Rates", Aggregate::Max, Some("Sum of Rates")),
        ] {
            assert_eq!(
                read(text),
                Ok((function, column.map(str::to_owned))),
                "{text}"
            );
        }
        for (text, why) in [
            ("Total of Amount", "Sum, Average, Count"),
            (
                "Sum of Deposits",
                "No column called Deposits. Columns here: Branch, Month",
            ),
            ("Sum of Branch", "doesn't hold numbers"),
            ("Sum", "is no summary here"),
        ] {
            let said = read(text).unwrap_err();
            assert!(said.contains(why), "{text}: {said}");
        }
    }

    #[test]
    fn a_layout_takes_only_columns_that_are_there() {
        let mut notes = Vec::new();
        let ask = PivotAsk {
            rows: names(&["branch"]),
            values: names(&["Amount"]),
            ..PivotAsk::default()
        };
        let made = read_layout(&ask, PivotLayout::default(), &fields(), &mut notes).unwrap();
        assert_eq!(made.rows[0].as_str(), "Branch");
        // A change keeps the rest, but for what the source no longer has.
        let was = PivotLayout {
            rows: vec![column_name("Branch").unwrap(), column_name("Old").unwrap()],
            totals: GroupTotals::Grand,
            ..made
        };
        let ask = PivotAsk {
            columns: names(&["Month"]),
            ..PivotAsk::default()
        };
        let made = read_layout(&ask, was.clone(), &fields(), &mut notes).unwrap();
        assert_eq!(
            (made.rows.len(), made.columns.len(), made.totals),
            (1, 1, GroupTotals::Grand)
        );
        assert_eq!(notes, ["The source no longer has Old, so it was left out."]);

        for (ask, why) in [
            (
                PivotAsk {
                    rows: names(&["Nope"]),
                    ..PivotAsk::default()
                },
                "No column called Nope. Columns here: Branch",
            ),
            (
                PivotAsk {
                    columns: names(&["Branch"]),
                    ..PivotAsk::default()
                },
                "Branch is there twice",
            ),
            (
                PivotAsk {
                    rows: names(&[]),
                    values: names(&[]),
                    ..PivotAsk::default()
                },
                "at least one column",
            ),
        ] {
            let said = read_layout(&ask, was.clone(), &fields(), &mut notes).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
    }

    /// What `ask` makes of `was`.
    fn read(ask: &PivotAsk, was: &PivotLayout) -> Result<PivotLayout> {
        read_layout(ask, was.clone(), &fields(), &mut Vec::new())
    }

    #[test]
    fn totals_and_formats_are_asked_for_by_name() {
        let ask = PivotAsk {
            rows: names(&["Branch", "Region"]),
            columns: names(&["Month"]),
            values: names(&["Amount", "Count", "Count of Branch"]),
            totals: Some(GroupTotals::Subtotals),
            subtotals_on_top: Some(true),
            total_column: Some(true),
            formats: names(&["Count : 0", "sum of amount: Thousands"]),
            ..PivotAsk::default()
        };
        let made = read(&ask, &PivotLayout::default()).unwrap();
        let formats = |l: &PivotLayout| -> Vec<Option<String>> {
            l.values.iter().map(|v| v.format.clone()).collect()
        };
        assert_eq!(
            formats(&made),
            [Some("thousands".into()), Some("0".into()), None]
        );
        assert!(made.subtotals_on_top && made.total_column);
        // What no longer applies goes: no columns, no subtotals.
        let fewer = PivotAsk {
            columns: names(&[]),
            totals: Some(GroupTotals::Grand),
            values: names(&["Count", "Max of Amount"]),
            ..PivotAsk::default()
        };
        let less = read(&fewer, &made).unwrap();
        assert!(!less.subtotals_on_top && !less.total_column);
        assert_eq!(formats(&less), [Some("0".into()), None]);

        let of = |formats: &[&str]| PivotAsk {
            formats: names(formats),
            ..PivotAsk::default()
        };
        assert_eq!(formats(&read(&of(&[]), &made).unwrap()), [None, None, None]);
        for (ask, why) in [
            (
                of(&["Average of Amount: 0"]),
                "No value called Average of Amount. Values here: Sum of Amount, Count, Count of Branch.",
            ),
            (of(&["Sum of Amount"]), "a colon and the format"),
            (
                of(&["Count: percnt"]),
                "percnt is no number format. Formats: general, number, thousands",
            ),
            (of(&["Count:"]), "An empty text is no number format"),
            (
                PivotAsk {
                    totals: Some(GroupTotals::Grand),
                    subtotals_on_top: Some(true),
                    ..PivotAsk::default()
                },
                "no subtotals to put on top",
            ),
            (
                PivotAsk {
                    columns: names(&[]),
                    total_column: Some(true),
                    ..PivotAsk::default()
                },
                "needs columns",
            ),
        ] {
            let said = read(&ask, &made).unwrap_err();
            assert!(said.contains(why), "{said}");
        }
    }

    #[test]
    fn the_steps_have_the_totals_and_an_old_pivot_keeps_its_look() {
        let layout = read(
            &PivotAsk {
                rows: names(&["Branch"]),
                columns: names(&["Month"]),
                values: names(&["Amount", "Count"]),
                totals: Some(GroupTotals::Grand),
                total_column: Some(true),
                formats: names(&["Count: 0"]),
                ..PivotAsk::default()
            },
            &PivotLayout::default(),
        )
        .unwrap();
        // A month called Total leaves the Total column another name.
        let key = column_name("Month").unwrap();
        let found = [("Total", "a"), ("Feb", "b")]
            .map(|(name, v)| (name.to_owned(), Value::Text(v.to_owned())));
        let steps = |totals: Totals, values: &[PivotSummary]| {
            summing_steps(
                &layout.rows,
                Some((key.clone(), &found)),
                values,
                totals,
                None,
                &[],
            )
            .unwrap()
        };
        let one = steps(Totals::from(&layout), &layout.values[..1]);
        assert_eq!(one.columns, ["Branch", "Total", "Feb", "Total (2)"]);
        assert_eq!(one.total_columns, ["Total (2)"]);
        let both = steps(Totals::from(&layout), &layout.values);
        let made = both.steps;
        assert_eq!(made.len(), 1, "the pivot puts its rows in order: {made:?}");
        assert_eq!(both.columns[3], "Total · Sum of Amount (2)");
        let formats = column_formats(&layout, &made);
        let formatted: Vec<&str> = formats.iter().map(|(c, _)| c.as_str()).collect();
        assert_eq!(
            formatted,
            ["Total · Count", "Feb · Count", "Total · Count (2)"]
        );
        assert_eq!(as_shown(&layout, &made).totals, GroupTotals::Grand);

        // Before Phase 18: totals in the layout only, and a step to sort.
        let old = steps(Totals::default(), &layout.values).steps;
        assert_eq!(old.len(), 2);
        assert_eq!(as_shown(&layout, &old).totals, GroupTotals::None);
    }

    #[test]
    fn linked_columns_come_in_first() {
        let all = fields();
        let (region, amount) = (&all[5].name, &all[2].name);
        let steps = related_steps(&[amount, region, region], &all);
        assert_eq!(
            serde_json::to_value(&steps).unwrap(),
            serde_json::json!([{"op": "related", "relationship": "link1",
                "columns": [{"column": "Name", "as": "Region"}]}])
        );
    }
}

#[cfg(test)]
#[path = "pivot_look_tests.rs"]
mod look_tests;
