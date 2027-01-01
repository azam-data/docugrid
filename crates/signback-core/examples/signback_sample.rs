//! Writes sample files for trying the `signback` tool without a printer:
//!
//! - `signback-sample.pdf`: a two-page DocuGrid export with sign-back marks
//! - `signback-scan-p1-signed.png`: page 1, signed in blue, slightly turned
//! - `signback-scan-p2-upside-down.png`: page 2, signed in black, upside down
//! - `signback-scan-p1-tampered.png`: page 1, signed, with a figure struck
//!   through and part of a line whited out
//! - `signback-scan-p1-second-signer.png`: another copy of page 1, signed by
//!   somebody else, for a second round
//! - `other-program.pdf`: forms that DocuGrid did not make; pages 3 and 4 look
//!   the same
//! - `other-program-scan.png`: its page 4, signed
//!
//! ```text
//! cargo run --release -p signback-core --example signback_sample -- <folder>
//! ```
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

#[path = "../tests/support/foreign.rs"]
mod foreign;
#[path = "../tests/support/synth.rs"]
mod synth;

use std::path::PathBuf;

use synth::*;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&dir).expect("create folder");
    let write = |name: &str, bytes: &[u8]| {
        std::fs::write(dir.join(name), bytes).expect("write");
        println!("wrote {}", dir.join(name).display());
    };
    write("signback-sample.pdf", exported());
    for (name, png) in sample_scans() {
        write(name, &png);
    }
    let mut copy = page(0);
    signature(&mut copy, 30.0, 240.0, BLACK, 0.5);
    write(
        "signback-scan-p1-second-signer.png",
        &shoot(&copy, &FLATBED),
    );
    write("other-program.pdf", foreign::FORMS);
    let mut form = foreign::paper(foreign::FORMS, 3);
    signature(&mut form, 125.0, 246.0, BLUE, 0.5);
    write("other-program-scan.png", &shoot(&form, &FLATBED));
}
