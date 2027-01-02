//! DocuGrid Visual Pipeline (blueprint v2.2 §4.1, §5.2 "Applied Steps").
//!
//! * [`DataQueries`]: the typed JSON AST stored in `data_queries.json`
//!   (sources and Applied Steps pipelines). Parsing is strict
//!   (`deny_unknown_fields`, validated names, size limits).
//! * [`compile`]: turns a pipeline into **one parameterized `SELECT`** built
//!   from CTEs. There is no way to express raw SQL, so `COPY ... TO`,
//!   `ATTACH`, `INSTALL`, `LOAD`, `SET` and friends cannot be produced.
//! * [`TrustGate`]: linked files are never read until the user approves them
//!   in the current session; only approved paths reach DuckDB's
//!   `allowed_paths`.
//!
//! This crate is pure Rust with no I/O; the sandboxed worker
//! (`dgd-dataworker`) compiles and runs the queries.

mod arrange;
mod ast;
mod compile;
mod error;
mod formula;
mod names;
mod settings;
mod source;
pub mod sql;
pub mod steptext;
mod trust;

pub use arrange::{
    Arrange, BELOW, FieldOrder, KeepItems, KeepTest, MAX_TOP, OrderBy, month_place, range_label,
    range_number, range_start,
};
pub use ast::{
    Aggregate, AggregateColumn, BinaryOp, Cardinality, CaseBranch, ChangeEntry, CompareOp,
    Condition, DATA_QUERIES_VERSION, DataQueries, DateValue, Expr, Function, GroupTotals, Hop,
    Input, JoinColumn, JoinKey, JoinKind, Limits, MAX_CHANGE_LOG, MAX_FORMAT_CHARS, MAX_HOPS,
    MAX_LIMIT_ROWS, MAX_LOGGED_SQL_CHARS, MAX_PIPELINE_NAME_CHARS, MAX_RELATIONSHIPS, Pipeline,
    PivotFilter, PivotForm, PivotLayout, PivotMeasure, PivotSummary, PivotValue, RelatedColumn,
    Relationship, Rename, SUMMED_FIRST, ShowAs, SortKey, Step, TextOp, Value, ValueType,
    WindowFunction, is_iso_date, value_text,
};
pub use compile::{CompiledQuery, compile, register_view_sql};
pub use error::PipelineError;
pub use formula::{Calculated, MAX_FORMULA_CHARS, read_calculated, split_name};
pub use names::{ColumnName, Id, MAX_COLUMN_NAME_CHARS, MAX_ID_LEN, quote_ident};
pub use source::{Delimiter, ExternalPath, MAX_PATH_CHARS, Source, SourceKind};
pub use trust::{LinkedFile, TrustGate};
