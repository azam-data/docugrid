//! Writes sample files for trying the `signback` tool without a printer:
//!
//! - `signback-sample.pdf`: a two-page DocuGrid export with sign-back marks
//! - `signback-scan-p1-signed.png`: page 1, signed in blue, slightly turned
//! - `signback-scan-p2-upside-down.png`: page 2, signed in black, upside down
//! - `signback-scan-p1-tampered.png`: page 1, signed, with a figure struck
//!   through and part of a line whited out
//!
//! ```text
//! cargo run --release -p signback-core --example signback_sample -- <folder>
//! ```
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation
)]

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

    let mut p1 = page(0);
    signature(&mut p1, 120.0, 240.0, BLUE, 0.5);
    write("signback-scan-p1-signed.png", &shoot(&p1, &FLATBED));

    let mut p2 = page(1);
    signature(&mut p2, 30.0, 245.0, BLACK, 0.45);
    write(
        "signback-scan-p2-upside-down.png",
        &shoot(&rotate180(&p2), &FLATBED),
    );

    let mut t = p1.clone();
    let (y, x0, _) = text_line(&t, 60.0);
    line(&mut t, (x0 + 5.0, y), (x0 + 60.0, y), 0.4, BLACK);
    let (y2, x2, _) = text_line(&t, 80.0);
    for yy in px(y2 - 2.5) as usize..px(y2 + 2.5) as usize {
        for xx in px(x2 + 10.0) as usize..px(x2 + 30.0) as usize {
            t.v[yy * t.w + xx] = [0.99, 0.99, 0.98];
        }
    }
    write("signback-scan-p1-tampered.png", &shoot(&t, &FLATBED));
}
