//! `docugrid-dataworker`: the sandboxed DuckDB process.
//!
//! Started by DocuGrid with `--worker`; speaks length-prefixed JSON on
//! stdin/stdout (see `dgd_dataworker::protocol`). It never accepts SQL.

use std::io::{BufReader, BufWriter};
use std::process::ExitCode;

use dgd_dataworker::protocol::{
    FrameError, MAX_REQUEST_BYTES, PROTOCOL_VIOLATION, Request, Response, START_FAILED, read_frame,
    write_frame,
};
use dgd_dataworker::worker;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() != Some("--worker") {
        eprintln!("docugrid-dataworker is started by DocuGrid; it is not meant to be run by hand.");
        return ExitCode::from(2);
    }
    // Before anything can load a DLL: no current-directory or PATH lookups.
    dgd_dataworker::duck::harden_dll_search_path();
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = BufWriter::new(std::io::stdout().lock());
    let mut state = worker::Worker::default();
    loop {
        let req: Request = match read_frame(&mut input, MAX_REQUEST_BYTES) {
            Ok(r) => r,
            // The parent went away.
            Err(FrameError::Io(_)) => return ExitCode::SUCCESS,
            // Anything that is not a valid typed request (SQL text included)
            // ends the worker: there is no "try anyway" path.
            Err(e) => {
                eprintln!("protocol violation: {e}");
                return ExitCode::from(PROTOCOL_VIOLATION);
            }
        };
        let shutdown = matches!(req, Request::Shutdown);
        let resp = state.handle(req);
        let fatal = matches!(&resp, Response::Error { .. }) && !state.ready();
        if write_frame(&mut output, &resp).is_err() || shutdown || fatal {
            return if fatal {
                ExitCode::from(START_FAILED)
            } else {
                ExitCode::SUCCESS
            };
        }
    }
}
