//! DocuGrid `.dgd` container (blueprint v2.2 §7, Phase 1).
//!
//! A `.dgd` file is one of:
//!
//! * `DGRD` magic + a ZIP package (unprotected document), or
//! * `DGPQ` magic + a Mode A encrypted stream whose plaintext is that same
//!   ZIP package (passphrase-protected document; see [`dgd_crypto`]).
//!
//! Auto-recovery drafts of protected documents are `DGRC` containers.
//!
//! The ZIP is only ever handled in memory and is read through a hardened
//! reader ([`open`]): exact allow-list of entry names (so no path traversal
//! is possible), no symlinks, directories, ZIP encryption, ZIP64 or archive
//! comments, size, count and compression-ratio limits checked before
//! decompression, overlapping entries refused, every entry verified against
//! its declared size and CRC, assets verified against their BLAKE3 names,
//! and the manifest's `encrypted` flag checked against the container.
//!
//! Writing is deterministic ([`Package::to_bytes`]) and atomic ([`save`]).

mod container;
mod error;
mod names;
mod package;
mod save;
mod securebuf;
mod zipio;

pub use container::{ContainerKind, PLAIN_MAGIC};
pub use dgd_crypto as crypto;
pub use error::VaultError;
pub use names::{MAX_SNAPSHOT_NAME, PartKind, classify};
pub use package::{
    Credentials, Expect, LISTED_FORMAT_VERSION, Manifest, Opened, PACKAGE_FORMAT_VERSION, Package,
    Protection, TakenDocuments, VaultLimits, open,
};
pub use save::{
    DRAFT_EXTENSION, DraftHold, DraftId, DraftInfo, RecoveryStore, read_limited, save, write_atomic,
};
pub use securebuf::SecureBuf;
