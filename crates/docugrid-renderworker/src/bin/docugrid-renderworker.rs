//! `docugrid-renderworker`: lays DocuGrid documents out in a sandbox.
//!
//! Started by DocuGrid with `--worker`; speaks the framed protocol of
//! `docugrid_renderworker::protocol` on stdin and stdout. It never opens a
//! file and never uses the network.

use std::io::{BufReader, BufWriter};
use std::process::ExitCode;

use docugrid_renderworker::protocol::{
    FrameError, MAX_REQUEST_BLOBS, MAX_REQUEST_HEADER, PROTOCOL_VIOLATION, Request, read_message,
    write_message,
};
use docugrid_renderworker::worker::Worker;

fn main() -> ExitCode {
    if std::env::args().nth(1).as_deref() != Some("--worker") {
        eprintln!(
            "docugrid-renderworker is started by DocuGrid; it is not meant to be run by hand."
        );
        return ExitCode::from(2);
    }
    cap_memory();
    // Layout recurses deeply on nested content: run on a big stack.
    let main = std::thread::Builder::new()
        .name("renderworker".into())
        .stack_size(docugrid_typeset::job::STACK_SIZE)
        .spawn(serve);
    match main.map(std::thread::JoinHandle::join) {
        Ok(Ok(code)) => code,
        _ => ExitCode::FAILURE,
    }
}

/// On Linux there is no Job Object to cap the worker's memory, so the worker
/// caps its own (the cap of the Windows Job Object, plus room for the stack).
/// A file that needs more ends this worker, not the app or the machine.
#[cfg(target_os = "linux")]
fn cap_memory() {
    use rustix::process::{Resource, Rlimit, setrlimit};
    let cap = docugrid_renderworker::client::RENDER_MEMORY_BYTES + 512 * 1024 * 1024;
    let _ = setrlimit(
        Resource::Data,
        Rlimit {
            current: Some(cap),
            maximum: Some(cap),
        },
    );
}

#[cfg(not(target_os = "linux"))]
fn cap_memory() {}

fn serve() -> ExitCode {
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut output = BufWriter::new(std::io::stdout().lock());
    let mut state = Worker::default();
    loop {
        let (req, blobs): (Request, _) =
            match read_message(&mut input, MAX_REQUEST_HEADER, MAX_REQUEST_BLOBS) {
                Ok(m) => m,
                // The parent went away.
                Err(FrameError::Io(_)) => return ExitCode::SUCCESS,
                // Anything that is not a valid typed request ends the worker.
                Err(e) => {
                    eprintln!("protocol violation: {e}");
                    return ExitCode::from(PROTOCOL_VIOLATION);
                }
            };
        let shutdown = matches!(req, Request::Shutdown);
        let (resp, out) = state.handle(req, blobs);
        let refs: Vec<&[u8]> = out.iter().map(Vec::as_slice).collect();
        if write_message(&mut output, &resp, &refs).is_err() || shutdown {
            return ExitCode::SUCCESS;
        }
    }
}
