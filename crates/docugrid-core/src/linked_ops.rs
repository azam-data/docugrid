//! Columns of linked tables: which tables a Data view reaches through the
//! links of the Data panel, what their columns are called there, and the
//! Related columns steps that bring them in, for pivot tables and charts.
//!
//! A way to another table goes either towards the "one" side only, so each
//! row finds one row, or towards the "many" side only, whose rows are summed
//! up first. Never both: a value would then count more than once.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use docugrid_charts::ChartBinding;
use docugrid_pipeline::{
    Aggregate, Calculated, Cardinality, ColumnName, Condition, DataQueries, Expr, Hop, Id,
    Input as PipelineInput, MAX_HOPS, Pipeline, PivotSummary, RelatedColumn, SUMMED_FIRST, Step,
};

use super::data_ops::MATCH_COLUMN;
use super::pivot_ops::{Field, find, find_column, is_number};
use super::{Result, Session, table_label};
use crate::host::Host;
use crate::pivot::{Taken, column_name, free_name, words};

/// Most ways that are looked at from one table.
const MAX_WAYS: usize = 64;

/// What makes a field one of a linked table.
#[derive(Clone)]
pub(super) struct Linked {
    /// The table, and its name.
    pub to: Id,
    pub table: String,
    pub hops: Vec<Hop>,
    /// The column there.
    pub column: ColumnName,
    /// Each row here has many rows there, which are summed up first.
    pub many: bool,
    /// Many rows here share one row there.
    pub shared: bool,
    /// What the way goes through, where that isn't plain: it has more than
    /// one link, or there are other ways to the same table.
    pub way: Option<String>,
    /// The table here has this column already, by a step of its own.
    pub again: bool,
}

/// A link that a table can read another through.
struct Usable {
    hop: Hop,
    kind: Cardinality,
    other: Id,
    here: ColumnName,
    there: ColumnName,
}

/// A way to another table.
struct Way {
    to: Id,
    hops: Vec<Hop>,
    /// Towards the "many" side; `None` for one-to-one links only.
    many: Option<bool>,
    /// The tables in between, and the column of each link on its "many" side.
    through: Vec<String>,
    keys: Vec<String>,
    /// The last link's column there: the same values as the column before it.
    key: ColumnName,
    seen: BTreeSet<Id>,
}

impl Way {
    /// A link straight to the "one" side: those there were before Phase 19,
    /// whose names stay as they were.
    fn is_plain(&self) -> bool {
        self.hops.len() == 1 && self.many != Some(true)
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

/// The links of a table with these `columns`, from either side: a link is
/// the table's when the table, or what it is built on, is at that side.
fn usable_links(q: &DataQueries, id: &Id, columns: &[String]) -> Vec<Usable> {
    let chain = built_on(q, id);
    let has = |c: &ColumnName| columns.iter().any(|x| x.eq_ignore_ascii_case(c.as_str()));
    let links = q.relationships.iter().filter_map(|r| {
        let reverse = !(chain.contains(&r.many) && has(&r.many_column));
        if reverse && !(chain.contains(&r.one) && has(&r.one_column)) {
            return None;
        }
        let many = (&r.many, &r.many_column);
        let one = (&r.one, &r.one_column);
        let (here, other) = if reverse { (one, many) } else { (many, one) };
        Some(Usable {
            hop: Hop {
                relationship: r.id.clone(),
                reverse,
            },
            kind: r.kind,
            other: other.0.clone(),
            here: here.1.clone(),
            there: other.1.clone(),
        })
    });
    links.collect()
}

/// The ways from `source` to other tables, never through one table twice:
/// plain links first, then longer ways, then those to a "many" side.
fn ways(
    q: &DataQueries,
    source: &Id,
    columns_of: &mut impl FnMut(&Id) -> Option<Vec<String>>,
) -> Vec<Way> {
    let mut out: Vec<Way> = Vec::new();
    let mut todo: VecDeque<Option<usize>> = VecDeque::from([None]);
    while let Some(at) = todo.pop_front() {
        let from = at.map(|i| &out[i]);
        let table = from.map_or(source, |w| &w.to).clone();
        if from.is_some_and(|w| w.hops.len() >= MAX_HOPS) {
            continue;
        }
        let Some(columns) = columns_of(&table) else {
            continue;
        };
        for link in usable_links(q, &table, &columns) {
            let from = at.map(|i| &out[i]);
            let to_many = (link.kind == Cardinality::OneToMany).then_some(link.hop.reverse);
            let before = from.and_then(|w| w.many);
            let turns = before.is_some() && to_many.is_some() && before != to_many;
            let seen = from.is_some_and(|w| w.seen.contains(&link.other));
            if turns || seen || out.len() >= MAX_WAYS || columns_of(&link.other).is_none() {
                continue;
            }
            let mut seen = from.map_or_else(
                || built_on(q, source).into_iter().collect(),
                |w| w.seen.clone(),
            );
            seen.extend(built_on(q, &link.other));
            let and = |list: Option<&Vec<String>>, more: Option<String>| -> Vec<String> {
                list.into_iter().flatten().cloned().chain(more).collect()
            };
            let key = if link.hop.reverse {
                &link.there
            } else {
                &link.here
            };
            let way = Way {
                hops: from
                    .into_iter()
                    .flat_map(|w| w.hops.iter().cloned())
                    .chain([link.hop.clone()])
                    .collect(),
                many: before.or(to_many),
                through: and(
                    from.map(|w| &w.through),
                    from.map(|w| table_label(q, &w.to)),
                ),
                keys: and(from.map(|w| &w.keys), Some(key.to_string())),
                key: link.there.clone(),
                to: link.other,
                seen,
            };
            todo.push_back(Some(out.len()));
            out.push(way);
        }
    }
    out.sort_by_key(|w| (w.many == Some(true), w.hops.len()));
    out
}

/// What each way goes through, in words that tell it from the other ways to
/// the same table; `None` where a table has one way, of one link.
fn way_names(ways: &[Way]) -> Vec<Option<String>> {
    let forms: [fn(&Way) -> Vec<String>; 3] = [
        |w| w.through.clone(),
        |w| w.keys.clone(),
        |w| {
            let ids = w.hops.iter().map(|h| h.relationship.to_string());
            ids.collect()
        },
    ];
    let name = |w: &Way| {
        let same: Vec<&Way> = ways.iter().filter(|x| x.to == w.to).collect();
        if same.len() == 1 && w.hops.len() == 1 {
            return None;
        }
        let tells = |form: &&fn(&Way) -> Vec<String>| {
            let all: BTreeSet<Vec<String>> = same.iter().map(|x| form(x)).collect();
            all.len() == same.len() && !all.contains(&Vec::new())
        };
        let form = forms.iter().find(tells).unwrap_or(&forms[2]);
        Some(form(w).join(" and "))
    };
    ways.iter().map(name).collect()
}

/// The names that the Related columns steps of a saved pivot table gave to
/// columns of linked tables: they stay, whatever links are made later.
fn names_kept(saved: &[Step]) -> BTreeMap<(Vec<Hop>, String), String> {
    let mut out = BTreeMap::new();
    for step in saved {
        let Step::Related { columns, .. } = step else {
            continue;
        };
        for c in columns {
            let alias = c.alias.as_str();
            let name = match c.summary {
                None | Some(Aggregate::Sum) => Some(alias),
                Some(f) => alias.strip_suffix(&format!(" ({})", words(f).to_lowercase())),
            };
            if let Some(name) = name {
                let key = (step.hops(), c.column.as_str().to_lowercase());
                out.insert(key, name.to_owned());
            }
        }
    }
    out
}

/// The Related columns steps for `columns` (each with the way to its table):
/// one for each way, in the order in which they first come.
fn steps_for(columns: impl IntoIterator<Item = (Vec<Hop>, RelatedColumn)>) -> Vec<Step> {
    let mut out: Vec<(Vec<Hop>, Vec<RelatedColumn>)> = Vec::new();
    for (hops, column) in columns {
        match out.iter_mut().find(|(h, _)| *h == hops) {
            Some((_, there)) if there.iter().any(|c| c.alias == column.alias) => {}
            Some((_, there)) => there.push(column),
            None => out.push((hops, vec![column])),
        }
    }
    let step = |(hops, columns): (Vec<Hop>, Vec<RelatedColumn>)| {
        let mut hops = hops.into_iter();
        let first = hops.next()?;
        Some(Step::Related {
            relationship: first.relationship,
            reverse: first.reverse,
            then: hops.collect(),
            columns,
        })
    };
    out.into_iter().filter_map(step).collect()
}

/// The Related columns steps that bring in the linked fields in `used` that
/// have one row for each row here.
pub(super) fn related_steps(used: &[&ColumnName], fields: &[Field]) -> Vec<Step> {
    steps_for(used.iter().filter_map(|name| {
        let field = fields.iter().find(|f| f.name == **name)?;
        let linked = field.linked.as_ref().filter(|l| !l.many)?;
        let column = RelatedColumn {
            column: linked.column.clone(),
            alias: field.name.clone(),
            summary: None,
        };
        Some((linked.hops.clone(), column))
    }))
}

/// A column of a "many" side as a pivot table reads it: summed up for each
/// row here, under a name of its own.
pub(super) struct SummedFirst {
    field: ColumnName,
    function: Aggregate,
    alias: ColumnName,
}

/// Those that `values` and the `formulas` in them need. A sum has the
/// field's own name, which is how a formula reads it.
pub(super) fn summed_first(
    values: &[PivotSummary],
    formulas: &[Calculated],
    fields: &[Field],
) -> Result<Vec<SummedFirst>> {
    let is_many = |c: &ColumnName| {
        let field = fields.iter().find(|f| f.name == *c);
        field.is_some_and(|f| f.linked.as_ref().is_some_and(|l| l.many))
    };
    let mut wanted: Vec<(&ColumnName, Aggregate)> = Vec::new();
    for v in values {
        let Some(column) = &v.column else { continue };
        match formulas.iter().find(|f| f.name == *column) {
            Some(f) => wanted.extend(f.columns().into_iter().map(|c| (c, Aggregate::Sum))),
            None => wanted.push((column, v.function)),
        }
    }
    let mut taken: Taken = fields
        .iter()
        .map(|f| f.name.as_str().to_lowercase())
        .collect();
    let mut out: Vec<SummedFirst> = Vec::new();
    for (field, function) in wanted {
        let there = |s: &SummedFirst| s.field == *field && s.function == function;
        if !is_many(field) || out.iter().any(there) {
            continue;
        }
        let alias = if function == Aggregate::Sum {
            field.clone()
        } else {
            let name = format!("{field} ({})", words(function).to_lowercase());
            column_name(&free_name(&name, &mut taken))?
        };
        out.push(SummedFirst {
            field: field.clone(),
            function,
            alias,
        });
    }
    Ok(out)
}

/// The steps that bring in what is summed up first.
pub(super) fn first_steps(firsts: &[SummedFirst], fields: &[Field]) -> Vec<Step> {
    steps_for(firsts.iter().filter_map(|s| {
        let field = fields.iter().find(|f| f.name == s.field)?;
        let linked = field.linked.as_ref()?;
        let column = RelatedColumn {
            column: linked.column.clone(),
            alias: s.alias.clone(),
            summary: Some(s.function),
        };
        Some((linked.hops.clone(), column))
    }))
}

/// Has the summaries of a pivot table's own step read what was summed up
/// first: counts are added up, the smallest is the smallest of the smallest.
pub(super) fn read_summed(step: &mut Step, firsts: &[SummedFirst]) {
    let read = |function: &mut Aggregate, column: &mut Option<ColumnName>| {
        let is = |s: &&SummedFirst| Some(&s.field) == column.as_ref() && s.function == *function;
        if let Some(s) = firsts.iter().find(is) {
            if *function == Aggregate::Count {
                *function = Aggregate::Sum;
            }
            *column = Some(s.alias.clone());
        }
    };
    match step {
        Step::Group { aggregates, .. } => {
            for a in aggregates {
                read(&mut a.function, &mut a.column);
            }
        }
        Step::Pivot {
            function,
            column,
            measures,
            ..
        } => {
            read(function, column);
            for m in measures {
                read(&mut m.function, &mut m.column);
            }
        }
        _ => {}
    }
}

/// Refuses a summary of a "many" side that can't be made from the summaries
/// of its parts.
pub(super) fn check_first(text: &str, field: &Field, function: Aggregate) -> Result<()> {
    let Some(l) = field.linked.as_ref().filter(|l| l.many) else {
        return Ok(());
    };
    if SUMMED_FIRST.contains(&function) {
        return Ok(());
    }
    Err(format!(
        "{text}: a row here has many rows of {0}, which are summed up first. Use Sum, Count, Min \
         or Max of {1}. For another summary, make the pivot table on {0}.",
        l.table, field.name
    ))
}

/// What a person should know about how the linked columns in `used` and in
/// `values` are read.
pub(super) fn linked_notes(
    used: &[&ColumnName],
    values: &[PivotSummary],
    formulas: &[Calculated],
    fields: &[Field],
) -> Vec<String> {
    let of = |name: &ColumnName| {
        let field = fields.iter().find(|f| f.name == *name)?;
        Some((field, field.linked.as_ref()?))
    };
    let mut out: Vec<String> = Vec::new();
    for (field, l) in used.iter().filter_map(|n| of(n)) {
        // Its plain name was there before the other ways were.
        let plain = |w: &&String| !field.name.as_str().ends_with(&format!(" via {w}"));
        let Some(way) = l.way.as_ref().filter(plain) else {
            continue;
        };
        let others = fields.iter().filter(|f| {
            let same = |o: &Linked| o.to == l.to && o.column == l.column && o.hops != l.hops;
            f.linked.as_ref().is_some_and(same)
        });
        let others: Vec<&str> = others.map(|f| f.name.as_str()).collect();
        if !others.is_empty() {
            out.push(format!(
                "{} is read through {way}. Other ways to it: {}.",
                field.name,
                others.join(", ")
            ));
        }
    }
    let summed = values.iter().flat_map(|v| {
        let column = v.column.as_ref();
        match column.and_then(|c| formulas.iter().find(|f| f.name == *c)) {
            Some(f) => f.columns(),
            None if matches!(v.function, Aggregate::Sum | Aggregate::Product) => {
                column.into_iter().collect()
            }
            None => Vec::new(),
        }
    });
    for (field, l) in summed.filter_map(of).filter(|(_, l)| l.shared) {
        out.push(format!(
            "{} is added once for each row here, so its sums can be too large: many rows share \
             one row of {1}. To add it once, make the pivot table on {1}, whose values can use \
             the columns here.",
            field.name, l.table
        ));
    }
    let mut said = BTreeSet::new();
    out.retain(|n| said.insert(n.clone()));
    out
}

/// The view that a chart reads when it uses columns of linked tables.
pub(super) struct ChartView {
    pub binding: ChartBinding,
    /// The name of the view, when it was made for this.
    pub made: Option<String>,
}

impl<H: Host> Session<H> {
    /// The columns that a pivot table or a chart on `source` can use: its
    /// own, then those of the tables linked to it, with names that are free
    /// here. `saved` are the steps that it has now, whose names stay;
    /// `spoken` are names that it has for other things.
    pub(super) fn fields_of(
        &mut self,
        source: &Id,
        saved: &[Step],
        spoken: &[String],
    ) -> Result<Vec<Field>> {
        let own = self.view_columns(source)?;
        let mut read = BTreeMap::from([(source.clone(), Some(own.clone()))]);
        let q = self.doc.queries.clone();
        let ways = ways(&q, source, &mut |id| {
            let found = read
                .entry(id.clone())
                .or_insert_with(|| self.view_columns(id).ok());
            found.as_ref().map(|(columns, _)| columns.clone())
        });
        let mut taken: Taken = own.0.iter().map(|c| c.to_lowercase()).collect();
        let mut kept = names_kept(saved);
        kept.retain(|_, name| !taken.contains(&name.to_lowercase()));
        // What its own steps, or those of what it is built on, bring in.
        let chain = built_on(&q, source);
        let chain = chain.iter().filter_map(|id| q.pipeline(id));
        let mut brought = names_kept(&chain.flat_map(|p| p.steps.clone()).collect::<Vec<_>>());
        brought.retain(|_, name| taken.contains(&name.to_lowercase()));
        taken.extend(kept.values().map(|n| n.to_lowercase()));
        let mut out = Vec::new();
        for (name, kind) in own.0.iter().zip(own.1) {
            out.push(Field::plain(column_name(name)?, kind));
        }
        let names = way_names(&ways);
        for (way, through) in ways.iter().zip(names) {
            if !way.is_plain() {
                taken.extend(spoken.iter().map(|s| s.to_lowercase()));
            }
            let Some(Some((columns, types))) = read.get(&way.to) else {
                continue;
            };
            let table = table_label(&q, &way.to);
            let other_ways = ways.iter().filter(|w| w.to == way.to).count() > 1;
            for (column, kind) in columns.iter().zip(types) {
                // The other table's key is the same as the column before it.
                if column.eq_ignore_ascii_case(way.key.as_str()) {
                    continue;
                }
                let key = (way.hops.clone(), column.to_lowercase());
                let name = match (kept.get(&key), &through) {
                    (Some(name), _) => name.clone(),
                    (None, Some(through)) if other_ways && !way.is_plain() => {
                        free_name(&format!("{column} via {through}"), &mut taken)
                    }
                    _ if taken.contains(&column.to_lowercase()) => {
                        free_name(&format!("{table} {column}"), &mut taken)
                    }
                    _ => free_name(column, &mut taken),
                };
                let shared = |h: &Hop| {
                    let link = q.relationship(&h.relationship);
                    !h.reverse && link.is_some_and(|r| r.kind == Cardinality::OneToMany)
                };
                out.push(Field {
                    linked: Some(Linked {
                        to: way.to.clone(),
                        table: table.clone(),
                        hops: way.hops.clone(),
                        column: column_name(column)?,
                        many: way.many == Some(true),
                        shared: way.hops.iter().any(shared),
                        way: through.clone(),
                        again: brought.contains_key(&key) && !kept.contains_key(&key),
                    }),
                    ..Field::plain(column_name(&name)?, kind.clone())
                });
            }
        }
        Ok(out)
    }

    /// Sees to it that what `view` sums up first is added once: on the way to
    /// a "many" side, each key must be in one row only. Looked at again each
    /// time the view is read for the report, because the data can change.
    pub(super) fn check_added_once(&mut self, view: &Id) -> Result<()> {
        let mut looked = BTreeSet::new();
        for id in self.behind(view).views {
            let Some(p) = self.doc.queries.pipeline(&id).cloned() else {
                continue;
            };
            for (i, step) in p.steps.iter().enumerate() {
                let hops = step.hops();
                if p.off.contains(&i) || !self.doc.queries.leads_to_many(&hops) {
                    continue;
                }
                let last = self.leads_to(&hops);
                let mut at = (id.clone(), Some(i));
                for hop in &hops {
                    let Some(r) = self.doc.queries.relationship(&hop.relationship).cloned() else {
                        continue;
                    };
                    let (here, next) = if hop.reverse {
                        (r.one_column, r.many)
                    } else {
                        (r.many_column, r.one)
                    };
                    if looked.insert((at.clone(), here.clone())) {
                        let q = self.queries_upto(&at.0, at.1)?;
                        let repeated = self.count_keys(q, &at.0, &here, true)?;
                        if repeated > 0 {
                            let table = match (at.1, &p.input) {
                                (Some(_), PipelineInput::Pipeline(input)) => input,
                                _ => &at.0,
                            };
                            let table = table_label(&self.doc.queries, table);
                            let values = if repeated == 1 {
                                "1 value is".to_owned()
                            } else {
                                format!("{repeated} values are")
                            };
                            return Err(format!(
                                "{values} in more than one row of {table}, in its column {here}, so \
                                 {last} would be added more than once. Keep one row for each {here} \
                                 there, or make the pivot table on {last}."
                            ));
                        }
                    }
                    at = (next, None);
                }
            }
        }
        Ok(())
    }

    /// The name of the table that `hops` lead to.
    fn leads_to(&self, hops: &[Hop]) -> String {
        let q = &self.doc.queries;
        let last = hops.last().and_then(|h| {
            let r = q.relationship(&h.relationship)?;
            Some(if h.reverse { &r.many } else { &r.one })
        });
        last.map_or_else(String::new, |id| table_label(q, id))
    }

    /// Says how many rows of a "many" side that `steps` sum up first match
    /// nothing, as they are in no total.
    pub(super) fn left_out_notes(&mut self, steps: &[Step]) -> Result<Vec<String>> {
        let q = self.doc.queries.clone();
        let many = steps.iter().map(Step::hops);
        let hops: BTreeSet<Hop> = many.filter(|h| q.leads_to_many(h)).flatten().collect();
        let mut out = Vec::new();
        for hop in hops {
            let Some(r) = q.relationship(&hop.relationship) else {
                continue;
            };
            let (near, key, far) = if hop.reverse {
                (&r.one, &r.one_column, &r.many)
            } else {
                (&r.many, &r.many_column, &r.one)
            };
            let marker = column_name(MATCH_COLUMN)?;
            let mut q = self.queries_upto(far, None)?;
            if let Some(p) = q.pipelines.iter_mut().find(|p| p.id == *far) {
                p.steps.push(Step::Related {
                    relationship: r.id.clone(),
                    reverse: !hop.reverse,
                    then: Vec::new(),
                    columns: vec![RelatedColumn {
                        column: key.clone(),
                        alias: marker.clone(),
                        summary: None,
                    }],
                });
                p.steps.push(Step::Filter {
                    condition: Condition::IsNull {
                        expr: Expr::Column { name: marker },
                        null: true,
                    },
                });
            }
            let rows = self.count_rows(q, far)?;
            if rows > 0 {
                let (far, near) = (
                    table_label(&self.doc.queries, far),
                    table_label(&self.doc.queries, near),
                );
                out.push(if rows == 1 {
                    format!("1 row of {far} matches no row of {near}, so no total here has it.")
                } else {
                    format!(
                        "{rows} rows of {far} match no row of {near}, so no total here has them."
                    )
                });
            }
        }
        Ok(out)
    }

    /// Where `binding` names columns of linked tables, a Data view that has
    /// them, made now or there already, and the chart reads that one.
    pub(super) fn chart_view(&mut self, binding: ChartBinding) -> Result<ChartView> {
        let plain = |binding| ChartView {
            binding,
            made: None,
        };
        let Some(view) = &binding.view else {
            return Ok(plain(binding));
        };
        let view = Id::new(view.as_str()).map_err(|e| e.to_string())?;
        if self.doc.queries.relationships.is_empty() {
            return Ok(plain(binding));
        }
        let (own, _) = self.view_columns(&view)?;
        let asked = || {
            binding
                .category_column
                .iter()
                .chain(&binding.series_columns)
        };
        let has = |c: &String| own.iter().any(|o| o == c);
        if asked().all(has) {
            return Ok(plain(binding));
        }
        let fields = self.fields_of(&view, &[], &[])?;
        let mut next = binding.clone();
        let mut names: Vec<ColumnName> = Vec::new();
        let mut steps = Vec::new();
        if let Some(c) = &mut next.category_column {
            let field = find_column(&fields, c)?;
            *c = field.name.to_string();
            names.push(field.name.clone());
        }
        let mut firsts = Vec::new();
        for c in &mut next.series_columns {
            let field = find(&fields, c)?;
            *c = field.name.to_string();
            names.push(field.name.clone());
            if field.linked.as_ref().is_some_and(|l| l.many) {
                if !is_number(&field.kind) {
                    return Err(format!("{} holds no numbers to add up.", field.name));
                }
                firsts.push(SummedFirst {
                    field: field.name.clone(),
                    function: Aggregate::Sum,
                    alias: field.name.clone(),
                });
            }
        }
        steps.extend(related_steps(&names.iter().collect::<Vec<_>>(), &fields));
        steps.extend(first_steps(&firsts, &fields));
        if steps.is_empty() {
            return Ok(plain(next)); // its own, in other letters
        }
        // A view that only brings in linked columns isn't built on again.
        let q = &self.doc.queries;
        let mut input = view.clone();
        if let Some(p) = q.pipeline(&view)
            && let PipelineInput::Pipeline(base) = &p.input
            && p.pivot.is_none()
            && p.off.is_empty()
            && !p.steps.is_empty()
            && p.steps.iter().all(|s| !s.hops().is_empty())
        {
            input = base.clone();
            steps.splice(0..0, p.steps.clone());
        }
        let input = PipelineInput::Pipeline(input);
        let there = q.pipelines.iter().find(|p| {
            p.input == input && p.steps == steps && p.off.is_empty() && p.pivot.is_none()
        });
        if let Some(p) = there {
            next.view = Some(p.id.to_string());
            return Ok(plain(next));
        }
        let PipelineInput::Pipeline(base) = &input else {
            return Ok(plain(next));
        };
        let brought: Vec<String> = names_of(&steps).iter().map(ToString::to_string).collect();
        let name = format!("{} with {}", table_label(q, base), brought.join(", "));
        let name: String = name.chars().take(120).collect();
        let mut taken: Taken = q
            .pipelines
            .iter()
            .map(|p| table_label(q, &p.id).to_lowercase())
            .collect();
        let name = free_name(&name, &mut taken);
        let id = self.next_data_id("view")?;
        let mut q = self.doc.queries.clone();
        q.pipelines.push(Pipeline {
            id: id.clone(),
            input,
            steps,
            off: Vec::new(),
            name: Some(name.clone()),
            pivot: None,
        });
        self.set_queries(q)?;
        next.view = Some(id.to_string());
        Ok(ChartView {
            binding: next,
            made: Some(name),
        })
    }
}

/// The names that Related columns steps bring in.
fn names_of(steps: &[Step]) -> Vec<&ColumnName> {
    let columns = steps.iter().filter_map(|s| match s {
        Step::Related { columns, .. } => Some(columns),
        _ => None,
    });
    columns.flatten().map(|c| &c.alias).collect()
}

#[cfg(test)]
#[path = "linked_ops_tests.rs"]
mod tests;
