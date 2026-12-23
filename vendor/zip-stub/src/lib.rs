//! An empty stand-in for `zip` 8: see `DOCUGRID-PATCH.md`.
//!
//! Only what harper-core's `weirpack` module compiles against; every call
//! answers with [`result::ZipError`].

#![forbid(unsafe_code)]

use std::io::{Read, Result as IoResult, Write};
use std::marker::PhantomData;

use result::{ZipError, ZipResult};

pub mod result {
    /// The only answer there is.
    #[derive(Debug, Clone, Copy)]
    pub struct ZipError;

    pub type ZipResult<T> = Result<T, ZipError>;

    impl std::fmt::Display for ZipError {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("rule packs are not supported in DocuGrid")
        }
    }

    impl std::error::Error for ZipError {}
}

pub mod write {
    use std::marker::PhantomData;

    #[derive(Debug, Clone, Copy)]
    pub struct FileOptions<T>(PhantomData<T>);

    impl<T> Default for FileOptions<T> {
        fn default() -> Self {
            Self(PhantomData)
        }
    }

    impl<T> FileOptions<T> {
        #[must_use]
        pub fn compression_method(self, _method: super::CompressionMethod) -> Self {
            self
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum CompressionMethod {
    Deflated,
}

#[derive(Debug)]
pub struct ZipArchive<R>(PhantomData<R>);

impl<R> ZipArchive<R> {
    pub fn new(_reader: R) -> ZipResult<Self> {
        Err(ZipError)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        0
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        true
    }

    pub fn by_index(&mut self, _index: usize) -> ZipResult<ZipFile> {
        Err(ZipError)
    }
}

#[derive(Debug)]
pub struct ZipFile(());

impl ZipFile {
    #[must_use]
    pub fn is_dir(&self) -> bool {
        false
    }

    #[must_use]
    pub fn name(&self) -> &str {
        ""
    }
}

impl Read for ZipFile {
    fn read(&mut self, _buf: &mut [u8]) -> IoResult<usize> {
        Err(std::io::Error::other(ZipError))
    }
}

#[derive(Debug)]
pub struct ZipWriter<W>(PhantomData<W>);

impl<W> ZipWriter<W> {
    pub fn new(_inner: W) -> Self {
        Self(PhantomData)
    }

    pub fn start_file<S, T>(&mut self, _name: S, _options: write::FileOptions<T>) -> ZipResult<()> {
        Err(ZipError)
    }

    pub fn finish(self) -> ZipResult<W> {
        Err(ZipError)
    }
}

impl<W> Write for ZipWriter<W> {
    fn write(&mut self, _buf: &[u8]) -> IoResult<usize> {
        Err(std::io::Error::other(ZipError))
    }

    fn flush(&mut self) -> IoResult<()> {
        Ok(())
    }
}
