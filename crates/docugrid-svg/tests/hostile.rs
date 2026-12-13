//! Phase 3 exit gate: malicious SVG is stripped.

use docugrid_svg::{SvgError, sanitize};

fn clean(svg: &str) -> String {
    sanitize(svg).expect("accepted").svg
}

const NS: &str = r#"xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#;

#[test]
fn scripts_and_handlers_are_removed() {
    let svg = format!(
        r#"<svg {NS} onload="alert(1)"><script>alert(2)</script><script xlink:href="https://evil.example/x.js"/><rect width="10" height="10" onclick="steal()" fill="red"/></svg>"#
    );
    let out = sanitize(&svg).expect("accepted");
    assert!(!out.svg.contains("script"), "{}", out.svg);
    assert!(!out.svg.contains("alert"), "{}", out.svg);
    assert!(!out.svg.contains("onload") && !out.svg.contains("onclick"));
    assert!(out.svg.contains(r#"fill="red""#));
    assert!(out.report.removed_elements.iter().any(|e| e == "script"));
}

#[test]
fn external_references_are_removed() {
    let svg = format!(
        r##"<svg {NS}>
          <image href="https://tracker.example/pixel.png" width="1" height="1"/>
          <image xlink:href="file:///C:/Windows/win.ini" width="1" height="1"/>
          <image href="\\server\share\a.png"/>
          <use xlink:href="other.svg#icon"/>
          <use href="#ok"/>
          <rect fill="url(https://evil.example/a)" stroke="url(#grad)" width="1" height="1"/>
          <rect style="fill:url('http://x');stroke:blue" width="1" height="1"/>
          <a href="javascript:alert(1)"><text>link</text></a>
        </svg>"##
    );
    let out = clean(&svg).replace("http://www.w3.org/2000/svg", "");
    for bad in [
        "tracker",
        "file:",
        "win.ini",
        "server",
        "other.svg",
        "evil",
        "http",
        "javascript",
    ] {
        assert!(!out.contains(bad), "{bad} survived: {out}");
    }
    assert!(out.contains(r##"href="#ok""##));
    assert!(out.contains(r##"stroke="url(#grad)""##));
    assert!(out.contains("<text>link</text>"), "link text kept: {out}");
}

#[test]
fn foreign_content_styles_and_animation_are_removed() {
    let svg = format!(
        r#"<svg {NS}>
          <style>@import url(https://evil.example/a.css); rect {{ fill: url(https://x) }}</style>
          <foreignObject><iframe xmlns="http://www.w3.org/1999/xhtml" src="https://evil.example"/></foreignObject>
          <animate attributeName="href" to="javascript:alert(1)"/>
          <set attributeName="onload" to="alert(1)"/>
          <rect width="1" height="1" style="fill:red;behavior:url(x.htc);background:url(x)"/>
          <rect width="1" height="1" fill="re\64 "/>
        </svg>"#
    );
    let out = clean(&svg);
    for bad in [
        "style>",
        "@import",
        "foreignObject",
        "iframe",
        "animate",
        "<set",
        "behavior",
        "\\",
    ] {
        assert!(!out.contains(bad), "{bad} survived: {out}");
    }
}

#[test]
fn inline_png_images_are_kept() {
    let svg = format!(
        r#"<svg {NS}><image width="1" height="1" xlink:href="data:image/png;base64,iVBORw0KGgo="/><image href="data:image/svg+xml;base64,PHN2Zz4="/><image href="data:text/html,&lt;script&gt;"/></svg>"#
    );
    let out = clean(&svg);
    assert!(out.contains("data:image/png;base64,iVBORw0KGgo="));
    assert!(!out.contains("svg+xml") && !out.contains("text/html"));
}

#[test]
fn dtds_and_entity_bombs_are_refused() {
    let bomb = r#"<?xml version="1.0"?><!DOCTYPE lolz [<!ENTITY lol "lol"><!ENTITY lol2 "&lol;&lol;&lol;&lol;&lol;">]><svg xmlns="http://www.w3.org/2000/svg"><text>&lol2;</text></svg>"#;
    assert!(matches!(sanitize(bomb), Err(SvgError::Xml(_))));
    let xxe = r#"<!DOCTYPE svg [<!ENTITY xxe SYSTEM "file:///etc/passwd">]><svg xmlns="http://www.w3.org/2000/svg"><text>&xxe;</text></svg>"#;
    assert!(matches!(sanitize(xxe), Err(SvgError::Xml(_))));
}

#[test]
fn wrong_roots_size_and_depth_are_refused() {
    assert_eq!(
        sanitize(r#"<html xmlns="http://www.w3.org/1999/xhtml"/>"#),
        Err(SvgError::NotSvg)
    );
    assert_eq!(sanitize("<svg/>"), Err(SvgError::NotSvg), "no namespace");
    let deep = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg">{}{}</svg>"#,
        "<g>".repeat(100),
        "</g>".repeat(100)
    );
    assert_eq!(sanitize(&deep), Err(SvgError::TooDeep));
    let big = " ".repeat(docugrid_svg::MAX_SVG_BYTES + 1);
    assert_eq!(sanitize(&big), Err(SvgError::TooLarge));
}

#[test]
fn text_is_escaped_and_output_reparses() {
    let svg = format!(r#"<svg {NS}><text x="1">a &lt; b &amp; "c"</text></svg>"#);
    let out = clean(&svg);
    assert!(out.contains("a &lt; b &amp;"));
    let again = sanitize(&out).expect("output is valid SVG");
    assert!(again.report.is_clean());
    assert_eq!(again.svg, out, "sanitizing is idempotent");
}
