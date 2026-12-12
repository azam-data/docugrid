//! The Typst world must never reach the filesystem, packages or the clock.

use docugrid_typeset::{Conformance, PdfDate, RenderOptions, TypesetError, render_pdf};

fn compile(markup: &str) -> Result<Vec<u8>, TypesetError> {
    let created = PdfDate {
        year: 2026,
        month: 1,
        day: 1,
        hour: 0,
        minute: 0,
        second: 0,
    };
    render_pdf(
        markup,
        &RenderOptions {
            conformance: Conformance::Tagged,
            created,
        },
    )
}

fn assert_denied(markup: &str) {
    match compile(markup) {
        Err(TypesetError::Compile(_)) => {}
        other => panic!("expected a compile error for {markup:?}, got {other:?}"),
    }
}

#[test]
fn plain_document_compiles() {
    compile("Hello").expect("compiles");
}

#[test]
fn reading_local_files_is_denied() {
    assert_denied(r#"#read("main.typ")"#);
    assert_denied(r#"#read("/etc/passwd")"#);
    assert_denied(r#"#read("../../Cargo.toml")"#);
    assert_denied(r#"#read("C:/Windows/win.ini")"#);
}

#[test]
fn images_and_data_files_are_denied() {
    assert_denied(r#"#image("logo.png")"#);
    assert_denied(r#"#json("data.json")"#);
    assert_denied(r#"#csv("/tmp/data.csv")"#);
}

#[test]
fn includes_and_packages_are_denied() {
    assert_denied(r#"#include "other.typ""#);
    assert_denied(r#"#import "@preview/cetz:0.3.0": canvas"#);
}

#[test]
fn clock_is_unavailable() {
    assert_denied("#datetime.today().display()");
}
