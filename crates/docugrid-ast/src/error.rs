use thiserror::Error;

/// Errors from parsing, validating or editing the AST.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AstError {
    /// `document.json` is not valid JSON or does not match the schema.
    #[error("document.json does not match the schema: {0}")]
    Schema(String),
    /// `documents.json` does not hold together.
    #[error("list of documents: {0}")]
    BadList(String),
    /// A value breaks a validation rule. `at` is a path such as
    /// `sections[2].blocks[5].inlines[0].marks.color`.
    #[error("invalid value at {at}: {reason}")]
    Invalid { at: String, reason: &'static str },
    /// A document setting is not acceptable.
    #[error("document settings: {0}")]
    Setting(String),
    /// A size or count limit was exceeded.
    #[error("document exceeds a limit: {0}")]
    Limit(&'static str),
    /// An ID is used twice.
    #[error("duplicate id {0}")]
    DuplicateId(String),
    /// A command names a section that does not exist.
    #[error("no section with id {0}")]
    UnknownSection(String),
    /// A command names a block that does not exist.
    #[error("no block with id {0}")]
    UnknownBlock(String),
    /// A command names a comment that does not exist.
    #[error("no comment with id {0}")]
    UnknownComment(String),
    /// A command names a saved text that does not exist.
    #[error("no saved text called {0}")]
    UnknownSavedText(String),
    /// A command names a source that does not exist.
    #[error("no source with id {0}")]
    UnknownSource(String),
    /// A command's position is out of range.
    #[error("position {index} is out of range (length {len})")]
    OutOfRange { index: usize, len: usize },
    /// The operation would leave the document without any section.
    #[error("a document must keep at least one section")]
    LastSection,
    /// The random ID generator failed.
    #[error("system random number generator unavailable")]
    Random,
}
