//! Statements that change SQL tables and saved SQL views (part 4b-6b).
//!
//! A *saved SQL view* is a source holding one read-only query, whose Data
//! view has no Applied Steps (part 4b-6b-2). SQL may create, replace or drop
//! one; DuckDB runs none of these statements, it only checks the query.
//!
//! A *SQL table* is a table DocuGrid keeps inside the document (a snapshot
//! source, saved as `snapshots/<id>.parquet`) whose Data view has no Applied
//! Steps. SQL may create one, change its rows, columns or name, or drop it.
//! Nothing else can be written: linked files, pasted data, Calc tables and
//! Data views stay read-only.
//!
//! Each statement is checked field by field. Anything sqlparser-rs accepts
//! that is not on the list below (other dialects' options, constraints,
//! defaults, `RETURNING`, `ON CONFLICT`, several operations at once) is
//! refused. Every expression and table inside is still walked by the read
//! check, and the worker asks DuckDB's own parser about the `SELECT` parts
//! ([`CheckedChange::probes`]) before it runs anything.

use std::collections::{BTreeMap, BTreeSet};

use sqlparser::ast::{
    AlterColumnOperation, AlterTable, AlterTableOperation, AssignmentTarget, ColumnDef,
    CreateTable, CreateTableOptions, CreateView, DataType, Delete, FromTable, Ident, Insert,
    ObjectName, ObjectType, RenameTableNameKind, Statement, TableFactor, TableObject,
    TableWithJoins, Update, UpdateTableFromKind,
};

use super::{SqlError, refuse, reserved_name, single};
use crate::ast::{DataQueries, Input};
use crate::names::Id;
use crate::source::SourceKind;

/// Longest name of a new SQL table, in characters.
pub const MAX_TABLE_NAME_CHARS: usize = 60;
/// Most columns a SQL table may have.
pub const MAX_TABLE_COLUMNS: usize = 1_000;

/// What a change statement does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// `CREATE TABLE name (...)` or `CREATE TABLE name AS SELECT ...`.
    Create,
    /// `CREATE OR REPLACE TABLE name ...` over an existing SQL table.
    Replace,
    /// `INSERT INTO`.
    Insert,
    /// `UPDATE`.
    Update,
    /// `DELETE FROM`.
    Delete,
    /// `ALTER TABLE` adding, dropping or renaming a column, or changing its type.
    Alter,
    /// `ALTER TABLE name RENAME TO new` (DocuGrid renames; DuckDB runs nothing).
    Rename,
    /// `DROP TABLE name` (DocuGrid removes it; DuckDB runs nothing).
    Drop,
    /// `CREATE VIEW name AS query`: a new saved SQL view.
    CreateView,
    /// `CREATE OR REPLACE VIEW name AS query` over a saved SQL view.
    ReplaceView,
    /// `DROP VIEW name`.
    DropView,
}

impl ChangeKind {
    /// The `duckdb_prepared_statement_type` the statement must prepare as, or
    /// `None` when DuckDB does not run it.
    #[must_use]
    pub fn duckdb_type(self) -> Option<i32> {
        match self {
            Self::Create | Self::Replace => Some(7),
            Self::Insert => Some(2),
            Self::Update => Some(3),
            Self::Delete => Some(5),
            Self::Alter => Some(9),
            Self::Rename | Self::Drop | Self::CreateView | Self::ReplaceView | Self::DropView => {
                None
            }
        }
    }

    /// Whether the statement makes, replaces or drops a saved SQL view.
    #[must_use]
    pub fn is_view(self) -> bool {
        matches!(self, Self::CreateView | Self::ReplaceView | Self::DropView)
    }

    /// Whether the statement makes the table from nothing (its result lives
    /// in `main`, not in a copy of the old table).
    #[must_use]
    pub fn creates(self) -> bool {
        matches!(self, Self::Create | Self::Replace)
    }

    /// Whether DuckDB reports a count of changed rows.
    #[must_use]
    pub fn counts_rows(self) -> bool {
        matches!(self, Self::Insert | Self::Update | Self::Delete)
    }
}

/// A change statement that passed the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckedChange {
    /// What it does.
    pub kind: ChangeKind,
    /// The SQL table it writes (lower case).
    pub target: String,
    /// The name as typed, for a new table (the table's shown name).
    pub shown: String,
    /// The new name, for [`ChangeKind::Rename`] (as typed).
    pub new_name: Option<String>,
    /// The Data views it reads (lower case; may include the target).
    pub reads: BTreeSet<String>,
    /// `SELECT` statements holding every expression and table of the
    /// statement, for DuckDB's parser to check before anything runs. For a
    /// saved SQL view, the one probe is the view's query as it is saved.
    pub probes: Vec<String>,
}

/// The document's own SQL tables and saved SQL views, by SQL name: the
/// only things SQL may change.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Owned {
    /// SQL tables: SQL name -> snapshot source.
    pub tables: BTreeMap<String, Id>,
    /// Saved SQL views: SQL name -> SQL view source.
    pub views: BTreeMap<String, Id>,
}

/// The document's SQL tables and saved SQL views.
#[must_use]
pub fn owned(queries: &DataQueries) -> Owned {
    Owned {
        tables: owned_of(queries, |k| matches!(k, SourceKind::Snapshot { .. })),
        views: owned_of(queries, |k| matches!(k, SourceKind::SqlView { .. })),
    }
}

/// A statement that passed the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Checked {
    /// A read.
    Read(super::CheckedRead),
    /// A change to a SQL table.
    Change(CheckedChange),
}

/// The SQL tables of a document: SQL name → snapshot source. A Data view
/// is a SQL table when it reads a snapshot source directly, has no Applied
/// Steps, and is the first view on that source.
#[must_use]
pub fn owned_tables(queries: &DataQueries) -> BTreeMap<String, Id> {
    owned_of(queries, |k| matches!(k, SourceKind::Snapshot { .. }))
}

fn owned_of(queries: &DataQueries, kind: fn(&SourceKind) -> bool) -> BTreeMap<String, Id> {
    let mut seen = BTreeSet::new();
    let mut out = BTreeMap::new();
    for (name, pid) in super::sql_names(queries) {
        let Some(p) = queries.pipelines.iter().find(|p| p.id == pid) else {
            continue;
        };
        let Input::Source(s) = &p.input else { continue };
        if !seen.insert(s.clone()) {
            continue;
        }
        let fits = queries.sources.iter().any(|x| &x.id == s && kind(&x.kind));
        if fits && p.steps.is_empty() {
            out.insert(name, s.clone());
        }
    }
    out
}

fn bare(name: &ObjectName) -> Result<&Ident, SqlError> {
    match single(name) {
        Some(i) if i.quote_style.is_none() || i.quote_style == Some('"') => Ok(i),
        _ => refuse(format!(
            "{name} isn't a table name DocuGrid can use. Use a name on its own, with no schema in front."
        )),
    }
}

/// The SQL table a statement writes.
fn existing<V>(
    name: &ObjectName,
    views: &BTreeMap<String, V>,
    owned: &Owned,
) -> Result<String, SqlError> {
    let id = bare(name)?;
    let lower = id.value.to_ascii_lowercase();
    if owned.tables.contains_key(&lower) {
        Ok(lower)
    } else if owned.views.contains_key(&lower) {
        refuse(format!(
            "{v} is a saved SQL view, so it has no rows of its own to change. Change its query with CREATE OR REPLACE VIEW {v} AS ..., or remove it with DROP VIEW {v}.",
            v = id.value
        ))
    } else if views.contains_key(&lower) {
        refuse(format!(
            "{v} isn't a SQL table, so SQL can't change it. Copy it into one first: CREATE TABLE {v}_copy AS SELECT * FROM {v}",
            v = id.value
        ))
    } else {
        refuse(format!("There's no SQL table called {}.", id.value))
    }
}

/// A name for a new table: letters, digits and `_`, starting with a letter.
fn new_name<V>(id: &Ident, views: &BTreeMap<String, V>) -> Result<String, SqlError> {
    let v = &id.value;
    let plain = v.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
        && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if !plain || v.chars().count() > MAX_TABLE_NAME_CHARS {
        return refuse(format!(
            "{v} can't be a table name. Use up to 60 English letters, digits and _, starting with a letter."
        ));
    }
    let lower = v.to_ascii_lowercase();
    if reserved_name(&lower) || lower.starts_with("table_") || lower.starts_with("t_") {
        return refuse(format!(
            "{v} is a name DocuGrid keeps for itself. Pick another."
        ));
    }
    if views.contains_key(&lower) {
        return refuse(format!(
            "There's already a table or view called {v}. Pick another name, or use CREATE OR REPLACE to replace your own SQL table or view."
        ));
    }
    Ok(v.clone())
}

/// Column types a SQL table may use.
const TYPES: [&str; 31] = [
    "BOOLEAN",
    "BOOL",
    "TINYINT",
    "SMALLINT",
    "INT",
    "INTEGER",
    "INT2",
    "INT4",
    "INT8",
    "BIGINT",
    "HUGEINT",
    "UTINYINT",
    "USMALLINT",
    "UINTEGER",
    "UBIGINT",
    "REAL",
    "FLOAT",
    "FLOAT4",
    "FLOAT8",
    "DOUBLE",
    "DECIMAL",
    "NUMERIC",
    "VARCHAR",
    "TEXT",
    "STRING",
    "CHAR",
    "DATE",
    "TIME",
    "TIMESTAMP",
    "INTERVAL",
    "TIMESTAMPTZ",
];

fn check_type(t: &DataType) -> Result<(), SqlError> {
    let s = t.to_string().to_ascii_uppercase();
    let base = s.split(['(', ' ']).next().unwrap_or_default();
    let tail = &s[base.len()..];
    let tail_ok = tail.is_empty()
        || (tail.starts_with('(')
            && tail.ends_with(')')
            && tail[1..tail.len() - 1]
                .chars()
                .all(|c| c.is_ascii_digit() || c == ',' || c == ' '))
        || tail == " PRECISION"
        || tail == " WITH TIME ZONE";
    if TYPES.contains(&base) && tail_ok {
        Ok(())
    } else {
        refuse(format!(
            "The column type {t} isn't available for SQL tables. Use a number, text, true/false, date or time type."
        ))
    }
}

fn check_column(c: &ColumnDef) -> Result<(), SqlError> {
    if !c.options.is_empty() {
        return refuse(
            "SQL tables keep each column's name and type, not defaults, keys or NOT NULL rules. Leave those out.",
        );
    }
    if c.name.value.is_empty() || c.name.value.chars().count() > super::MAX_SQL_NAME_CHARS {
        return refuse("A column name must be 1 to 128 characters.");
    }
    check_type(&c.data_type)
}

/// The table a `FROM` item names, when it is a plain table.
fn plain_table(t: &TableWithJoins) -> Result<&ObjectName, SqlError> {
    match &t.relation {
        TableFactor::Table {
            name, args: None, ..
        } if t.joins.is_empty() => Ok(name),
        _ => refuse("Name one SQL table to change, with no join."),
    }
}

fn list(items: &[TableWithJoins]) -> String {
    items
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Checks the shape of a change statement and finds its target.
pub(super) fn check<V>(
    st: &Statement,
    views: &BTreeMap<String, V>,
    owned: &Owned,
) -> Result<CheckedChange, SqlError> {
    let change = |kind, target: String| CheckedChange {
        kind,
        shown: target.clone(),
        target,
        new_name: None,
        reads: BTreeSet::new(),
        probes: Vec::new(),
    };
    match st {
        Statement::CreateTable(c) => create(c, views, owned),
        Statement::Insert(i) => insert(i, views, owned),
        Statement::Update(u) => update(u, views, owned),
        Statement::Delete(d) => delete(d, views, owned),
        Statement::AlterTable(a) => alter(a, views, owned),
        Statement::Drop {
            object_type: ObjectType::Table,
            if_exists: false,
            names,
            cascade: false,
            restrict: false,
            purge: false,
            temporary: false,
            table: None,
        } => {
            let [name] = names.as_slice() else {
                return refuse("Drop one table at a time.");
            };
            Ok(change(ChangeKind::Drop, existing(name, views, owned)?))
        }
        Statement::Drop {
            object_type: ObjectType::View,
            if_exists: false,
            names,
            cascade: false,
            restrict: false,
            purge: false,
            temporary: false,
            table: None,
        } => {
            let [name] = names.as_slice() else {
                return refuse("Drop one view at a time.");
            };
            let id = bare(name)?;
            let lower = id.value.to_ascii_lowercase();
            if owned.views.contains_key(&lower) {
                Ok(change(ChangeKind::DropView, lower))
            } else if owned.tables.contains_key(&lower) {
                refuse(format!(
                    "{} is a SQL table. Remove it with DROP TABLE {}.",
                    id.value, id.value
                ))
            } else if views.contains_key(&lower) {
                refuse(format!(
                    "{} isn't a saved SQL view, so SQL can't drop it. Remove it in the Sources list.",
                    id.value
                ))
            } else {
                refuse(format!("There's no saved SQL view called {}.", id.value))
            }
        }
        Statement::Drop { .. } => {
            refuse("Use DROP TABLE name or DROP VIEW name, for one of your own, with nothing else.")
        }
        Statement::CreateView(v) => view(v, views, owned),
        _ => refuse(super::statement_refusal(st)),
    }
}

fn create<V>(
    c: &CreateTable,
    views: &BTreeMap<String, V>,
    owned: &Owned,
) -> Result<CheckedChange, SqlError> {
    if c.temporary || c.external || c.global.is_some() || c.transient || c.volatile {
        return refuse("SQL tables are kept in the document, so leave out TEMP and similar words.");
    }
    if c.if_not_exists {
        return refuse("Leave out IF NOT EXISTS: DocuGrid tells you when a name is taken.");
    }
    if !c.constraints.is_empty() {
        return refuse(
            "SQL tables keep each column's name and type, not keys or other rules. Leave those out.",
        );
    }
    if c.like.is_some() || c.clone.is_some() || c.columns.len() > MAX_TABLE_COLUMNS {
        return refuse("Make a SQL table from a column list or from AS SELECT ...");
    }
    for col in &c.columns {
        check_column(col)?;
    }
    let id = bare(&c.name)?;
    let lower = id.value.to_ascii_lowercase();
    let (kind, shown) = if c.or_replace && owned.tables.contains_key(&lower) {
        (ChangeKind::Replace, id.value.clone())
    } else if c.or_replace && owned.views.contains_key(&lower) {
        return refuse(format!(
            "{} is a saved SQL view. Replace it with CREATE OR REPLACE VIEW, or pick another name.",
            id.value
        ));
    } else if c.or_replace && views.contains_key(&lower) {
        return refuse(format!(
            "{} isn't a SQL table, so SQL can't replace it. Pick another name.",
            id.value
        ));
    } else {
        (ChangeKind::Create, new_name(id, views)?)
    };
    let mut probes = Vec::new();
    let expected = match (&c.query, c.columns.is_empty()) {
        (Some(q), true) => {
            probes.push(q.to_string());
            format!("TABLE {} AS {q}", c.name)
        }
        (None, false) => {
            let cols: Vec<String> = c.columns.iter().map(ToString::to_string).collect();
            format!("TABLE {} ({})", c.name, cols.join(", "))
        }
        _ => return refuse("Give either a column list or AS SELECT ..., not both."),
    };
    // Anything sqlparser read beyond these parts (other dialects' options)
    // shows up in its text, so the text must be exactly this.
    let head = if c.or_replace {
        "CREATE OR REPLACE "
    } else {
        "CREATE "
    };
    if c.to_string() != format!("{head}{expected}") {
        return refuse(
            "DocuGrid can't check this CREATE TABLE. Use CREATE TABLE name (column type, ...) or CREATE TABLE name AS SELECT ...",
        );
    }
    Ok(CheckedChange {
        kind,
        target: lower,
        shown,
        new_name: None,
        reads: BTreeSet::new(),
        probes,
    })
}

fn view<V>(
    v: &CreateView,
    views: &BTreeMap<String, V>,
    owned: &Owned,
) -> Result<CheckedChange, SqlError> {
    if v.or_alter
        || v.materialized
        || v.secure
        || v.temporary
        || v.if_not_exists
        || !v.columns.is_empty()
        || v.to.is_some()
        || v.params.is_some()
        || v.comment.is_some()
        || !v.cluster_by.is_empty()
        || v.with_no_schema_binding
        || v.copy_grants
        || !matches!(v.options, CreateTableOptions::None)
    {
        return refuse(
            "DocuGrid can't check this CREATE VIEW. Use CREATE VIEW name AS SELECT ..., with nothing else.",
        );
    }
    let id = bare(&v.name)?;
    let lower = id.value.to_ascii_lowercase();
    let (kind, shown) = if v.or_replace && owned.views.contains_key(&lower) {
        (ChangeKind::ReplaceView, id.value.clone())
    } else if v.or_replace && owned.tables.contains_key(&lower) {
        return refuse(format!(
            "{} is a SQL table. Replace it with CREATE OR REPLACE TABLE, or pick another name.",
            id.value
        ));
    } else if v.or_replace && views.contains_key(&lower) {
        return refuse(format!(
            "{} isn't a saved SQL view, so SQL can't replace it. Pick another name.",
            id.value
        ));
    } else {
        (ChangeKind::CreateView, new_name(id, views)?)
    };
    let query = v.query.to_string();
    let head = if v.or_replace {
        "CREATE OR REPLACE "
    } else {
        "CREATE "
    };
    if v.to_string() != format!("{head}VIEW {} AS {query}", v.name) {
        return refuse(
            "DocuGrid can't check this CREATE VIEW. Use CREATE VIEW name AS SELECT ..., with nothing else.",
        );
    }
    Ok(CheckedChange {
        kind,
        target: lower,
        shown,
        new_name: None,
        reads: BTreeSet::new(),
        probes: vec![query],
    })
}

fn insert<V>(
    i: &Insert,
    views: &BTreeMap<String, V>,
    owned: &Owned,
) -> Result<CheckedChange, SqlError> {
    let TableObject::TableName(name) = &i.table else {
        return refuse("Insert into a SQL table by its name.");
    };
    if i.or.is_some()
        || i.ignore
        || i.overwrite
        || !i.assignments.is_empty()
        || i.partitioned.is_some()
        || !i.after_columns.is_empty()
        || i.overriding.is_some()
        || i.has_table_keyword
        || i.on.is_some()
        || i.returning.is_some()
        || i.output.is_some()
        || i.replace_into
        || i.priority.is_some()
        || i.insert_alias.is_some()
        || i.settings.is_some()
        || i.format_clause.is_some()
        || !i.optimizer_hints.is_empty()
    {
        return refuse(
            "DocuGrid can't check this INSERT. Use INSERT INTO name [(columns)] VALUES ... or INSERT INTO name SELECT ...",
        );
    }
    let target = existing(name, views, owned)?;
    let Some(q) = &i.source else {
        return refuse("Give the rows to insert with VALUES or SELECT.");
    };
    if i.columns.iter().any(|c| single(c).is_none()) {
        return refuse("Name each column on its own.");
    }
    Ok(CheckedChange {
        kind: ChangeKind::Insert,
        shown: target.clone(),
        target,
        new_name: None,
        reads: BTreeSet::new(),
        probes: vec![q.to_string()],
    })
}

fn update<V>(
    u: &Update,
    views: &BTreeMap<String, V>,
    owned: &Owned,
) -> Result<CheckedChange, SqlError> {
    if u.on_cluster.is_some()
        || u.returning.is_some()
        || u.output.is_some()
        || u.or.is_some()
        || !u.order_by.is_empty()
        || u.limit.is_some()
        || u.settings.is_some()
        || !u.optimizer_hints.is_empty()
    {
        return refuse(
            "DocuGrid can't check this UPDATE. Use UPDATE name SET column = value [FROM ...] [WHERE ...]",
        );
    }
    let name = plain_table(&u.table)?;
    let target = existing(name, views, owned)?;
    if u.assignments.is_empty() {
        return refuse("Say which columns to set.");
    }
    let mut values = Vec::new();
    for a in &u.assignments {
        let AssignmentTarget::ColumnName(c) = &a.target else {
            return refuse("Set one column at a time: SET a = 1, b = 2.");
        };
        if c.0.len() > 2 {
            return refuse("Name each column on its own, or as table.column.");
        }
        values.push(a.value.to_string());
    }
    let mut from = u.table.to_string();
    match &u.from {
        Some(UpdateTableFromKind::AfterSet(t)) if !t.is_empty() => {
            from.push_str(", ");
            from.push_str(&list(t));
        }
        None => {}
        Some(_) => return refuse("Put FROM after SET: UPDATE name SET ... FROM other WHERE ..."),
    }
    if let Some(w) = &u.selection {
        values.push(format!("({w})"));
    }
    let mut probe = format!("SELECT {} FROM {from}", values.join(", "));
    if let Some(w) = &u.selection {
        probe.push_str(&format!(" WHERE {w}"));
    }
    Ok(CheckedChange {
        kind: ChangeKind::Update,
        shown: target.clone(),
        target,
        new_name: None,
        reads: BTreeSet::new(),
        probes: vec![probe],
    })
}

fn delete<V>(
    d: &Delete,
    views: &BTreeMap<String, V>,
    owned: &Owned,
) -> Result<CheckedChange, SqlError> {
    if !d.tables.is_empty()
        || d.on_cluster.is_some()
        || d.returning.is_some()
        || d.output.is_some()
        || !d.order_by.is_empty()
        || d.limit.is_some()
        || d.settings.is_some()
        || !d.optimizer_hints.is_empty()
    {
        return refuse(
            "DocuGrid can't check this DELETE. Use DELETE FROM name [USING ...] [WHERE ...]",
        );
    }
    let FromTable::WithFromKeyword(from) = &d.from else {
        return refuse("Use DELETE FROM name ...");
    };
    let [t] = from.as_slice() else {
        return refuse("Delete from one SQL table at a time.");
    };
    let name = plain_table(t)?;
    let target = existing(name, views, owned)?;
    let mut probe = format!("SELECT 1 FROM {t}");
    if let Some(using) = &d.using {
        probe.push_str(", ");
        probe.push_str(&list(using));
    }
    if let Some(w) = &d.selection {
        probe.push_str(&format!(" WHERE {w}"));
    }
    Ok(CheckedChange {
        kind: ChangeKind::Delete,
        shown: target.clone(),
        target,
        new_name: None,
        reads: BTreeSet::new(),
        probes: vec![probe],
    })
}

fn alter<V>(
    a: &AlterTable,
    views: &BTreeMap<String, V>,
    owned: &Owned,
) -> Result<CheckedChange, SqlError> {
    if a.if_exists
        || a.only
        || a.location.is_some()
        || a.on_cluster.is_some()
        || a.table_type.is_some()
    {
        return refuse("DocuGrid can't check this ALTER TABLE.");
    }
    let target = existing(&a.name, views, owned)?;
    let [op] = a.operations.as_slice() else {
        return refuse("Make one change per ALTER TABLE.");
    };
    let mut c = CheckedChange {
        kind: ChangeKind::Alter,
        shown: target.clone(),
        target,
        new_name: None,
        reads: BTreeSet::new(),
        probes: Vec::new(),
    };
    match op {
        AlterTableOperation::AddColumn {
            column_def,
            column_position: None,
            if_not_exists: false,
            ..
        } => check_column(column_def)?,
        AlterTableOperation::DropColumn {
            column_names,
            if_exists: false,
            drop_behavior: None,
            ..
        } if column_names.len() == 1 => {}
        AlterTableOperation::RenameColumn {
            new_column_name, ..
        } => {
            if new_column_name.value.is_empty()
                || new_column_name.value.chars().count() > super::MAX_SQL_NAME_CHARS
            {
                return refuse("A column name must be 1 to 128 characters.");
            }
        }
        AlterTableOperation::AlterColumn {
            op:
                AlterColumnOperation::SetDataType {
                    data_type, using, ..
                },
            ..
        } => {
            check_type(data_type)?;
            if let Some(u) = using {
                c.probes.push(format!("SELECT {u} FROM {}", a.name));
            }
        }
        AlterTableOperation::RenameTable {
            table_name: RenameTableNameKind::To(n) | RenameTableNameKind::As(n),
        } => {
            let id = bare(n)?;
            c.kind = ChangeKind::Rename;
            c.new_name = Some(new_name(id, views)?);
        }
        _ => {
            return refuse(
                "ALTER TABLE can add, drop or rename a column, change a column's type, or rename the table.",
            );
        }
    }
    Ok(c)
}
