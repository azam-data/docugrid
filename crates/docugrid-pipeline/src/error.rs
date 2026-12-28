use thiserror::Error;

/// Why a pipeline, source or query was refused.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PipelineError {
    /// `data_queries.json` (or an IPC message) is not valid JSON for the schema.
    #[error("invalid data query JSON: {0}")]
    Json(String),
    /// The input is larger than the configured limits allow.
    #[error("limit exceeded: {0}")]
    Limit(String),
    /// An identifier (source ID, pipeline ID, column or output name) is not acceptable.
    #[error("invalid name {name:?}: {reason}")]
    Name { name: String, reason: &'static str },
    /// A literal value is not acceptable (non-finite number, bad date, too long).
    #[error("invalid value: {0}")]
    Value(String),
    /// A step is structurally wrong (empty column list, duplicate output name, ...).
    #[error("invalid step {step} in pipeline {pipeline}: {reason}")]
    Step {
        pipeline: String,
        step: usize,
        reason: String,
    },
    /// A pipeline refers to a source or pipeline that does not exist.
    #[error("unknown reference {0:?}")]
    UnknownReference(String),
    /// Pipelines refer to each other in a loop.
    #[error("pipelines refer to each other in a cycle through {0:?}")]
    Cycle(String),
    /// A linked file path is not acceptable (relative, network share, device path, ...).
    #[error("refused file path: {0}")]
    Path(&'static str),
    /// A linked source has not been approved through the Trust Gate this session.
    #[error("source {0:?} has not been approved by the user")]
    NotTrusted(String),
    /// A step reads a setting that the document hasn't.
    #[error("this document has no setting named {0}")]
    Setting(String),
    /// A duplicate ID in `data_queries.json`.
    #[error("duplicate id {0:?}")]
    Duplicate(String),
}
