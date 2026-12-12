//! SVG sanitizer (blueprint §4.1 "Strip `<script>` and external `href`
//! attributes from all SVGs before rendering", §4.2 "sanitizes emitted SVG").
//!
//! Every SVG that reaches the renderer or the UI passes through
//! [`sanitize`]: charts from `charts-rs`, vectorised logos from `vtracer` and
//! SVG files the user imports.
//!
//! The sanitizer does not strip bad parts out of the input. It parses the
//! input with a strict XML parser (no DTD, so no entity expansion; a node
//! limit; a size limit) and then **writes a new document** that contains only
//! allow-listed elements and attributes. Anything it does not recognise is
//! left behind, so a trick it has never seen is dropped rather than copied.
//!
//! What never survives:
//! * `<script>`, `<foreignObject>`, `<style>`, `<iframe>`, animation
//!   elements (`<animate>`, `<set>`, ...), and every element outside the SVG
//!   namespace;
//! * event handlers (`onload`, `onclick`, ...) and every other attribute that
//!   is not on the list;
//! * references to anything outside the document: `href`/`xlink:href` may
//!   only point at an `#id` inside it, or (on `<image>`) be an inline
//!   `data:image/png` or `data:image/jpeg` base64 payload; `url(...)` in an
//!   attribute or `style` declaration may only be `url(#id)`;
//! * `javascript:`, `expression(`, `@import` and CSS escapes anywhere in an
//!   attribute value.

#![forbid(unsafe_code)]

use std::fmt::Write as _;

/// Largest SVG accepted, in bytes.
pub const MAX_SVG_BYTES: usize = 8 * 1024 * 1024;
/// Largest number of XML nodes accepted.
pub const MAX_NODES: u32 = 250_000;
/// Deepest element nesting accepted.
pub const MAX_DEPTH: usize = 64;

const SVG_NS: &str = "http://www.w3.org/2000/svg";
const XLINK_NS: &str = "http://www.w3.org/1999/xlink";

/// Why an SVG was refused outright.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum SvgError {
    /// Larger than [`MAX_SVG_BYTES`].
    #[error("SVG is larger than {MAX_SVG_BYTES} bytes")]
    TooLarge,
    /// Not well-formed XML, contains a DTD, or exceeds [`MAX_NODES`].
    #[error("SVG is not acceptable XML: {0}")]
    Xml(String),
    /// The root element is not `<svg>` in the SVG namespace.
    #[error("root element is not an SVG <svg> element")]
    NotSvg,
    /// Nested deeper than [`MAX_DEPTH`].
    #[error("SVG elements are nested more than {MAX_DEPTH} deep")]
    TooDeep,
}

/// What [`sanitize`] left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Elements (with their content) that were dropped.
    pub removed_elements: Vec<String>,
    /// Attributes that were dropped, as `element@attribute`.
    pub removed_attributes: Vec<String>,
}

impl Report {
    /// Whether the input came through unchanged in substance.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.removed_elements.is_empty() && self.removed_attributes.is_empty()
    }
}

/// A sanitized SVG document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CleanSvg {
    /// The rebuilt SVG text (UTF-8, no XML declaration).
    pub svg: String,
    /// What was left out.
    pub report: Report,
}

/// Elements that are copied (with their allowed attributes and children).
const ELEMENTS: &[&str] = &[
    "svg",
    "g",
    "defs",
    "symbol",
    "use",
    "path",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "text",
    "tspan",
    "textPath",
    "title",
    "desc",
    "linearGradient",
    "radialGradient",
    "stop",
    "clipPath",
    "mask",
    "pattern",
    "marker",
    "image",
];

/// Elements whose children are kept but which are themselves dropped
/// (a link in a chart is meaningless and could be clickable in the UI).
const UNWRAP: &[&str] = &["a", "switch"];

/// Attributes allowed on any copied element.
const ATTRIBUTES: &[&str] = &[
    "id",
    "class",
    "x",
    "y",
    "x1",
    "y1",
    "x2",
    "y2",
    "cx",
    "cy",
    "r",
    "rx",
    "ry",
    "fx",
    "fy",
    "width",
    "height",
    "d",
    "points",
    "transform",
    "viewBox",
    "preserveAspectRatio",
    "version",
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "opacity",
    "color",
    "clip-path",
    "clip-rule",
    "mask",
    "marker-start",
    "marker-mid",
    "marker-end",
    "display",
    "visibility",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "text-anchor",
    "dominant-baseline",
    "alignment-baseline",
    "baseline-shift",
    "letter-spacing",
    "word-spacing",
    "writing-mode",
    "direction",
    "dx",
    "dy",
    "rotate",
    "textLength",
    "lengthAdjust",
    "offset",
    "stop-color",
    "stop-opacity",
    "gradientUnits",
    "gradientTransform",
    "spreadMethod",
    "patternUnits",
    "patternContentUnits",
    "patternTransform",
    "clipPathUnits",
    "maskUnits",
    "maskContentUnits",
    "markerWidth",
    "markerHeight",
    "markerUnits",
    "refX",
    "refY",
    "orient",
    "vector-effect",
    "shape-rendering",
    "text-rendering",
    "image-rendering",
    "startOffset",
    "style",
];

/// CSS properties allowed inside a `style` attribute.
const STYLE_PROPERTIES: &[&str] = &[
    "fill",
    "fill-opacity",
    "fill-rule",
    "stroke",
    "stroke-width",
    "stroke-opacity",
    "stroke-linecap",
    "stroke-linejoin",
    "stroke-miterlimit",
    "stroke-dasharray",
    "stroke-dashoffset",
    "opacity",
    "color",
    "display",
    "visibility",
    "font-family",
    "font-size",
    "font-weight",
    "font-style",
    "text-anchor",
    "dominant-baseline",
    "stop-color",
    "stop-opacity",
    "clip-path",
    "mask",
    "letter-spacing",
    "word-spacing",
];

/// Elements on which an internal `#id` reference is allowed in `href`.
const HREF_INTERNAL: &[&str] = &[
    "use",
    "linearGradient",
    "radialGradient",
    "pattern",
    "textPath",
];

/// Sanitizes untrusted SVG text.
///
/// # Errors
/// [`SvgError`] when the input is refused as a whole (too large, not XML, has
/// a DTD, wrong root, too deep). Otherwise the result holds the rebuilt SVG
/// and a [`Report`] of what was left out.
pub fn sanitize(input: &str) -> Result<CleanSvg, SvgError> {
    if input.len() > MAX_SVG_BYTES {
        return Err(SvgError::TooLarge);
    }
    let options = roxmltree::ParsingOptions {
        allow_dtd: false,
        nodes_limit: MAX_NODES,
        ..roxmltree::ParsingOptions::default()
    };
    let doc = roxmltree::Document::parse_with_options(input, options)
        .map_err(|e| SvgError::Xml(e.to_string()))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace() != Some(SVG_NS) {
        return Err(SvgError::NotSvg);
    }
    let mut out = String::with_capacity(input.len().min(1 << 20));
    let mut report = Report::default();
    write_element(root, 0, &mut out, &mut report)?;
    Ok(CleanSvg { svg: out, report })
}

/// Sanitizes SVG bytes (must be UTF-8).
///
/// # Errors
/// As [`sanitize`]; non-UTF-8 input is [`SvgError::Xml`].
pub fn sanitize_bytes(input: &[u8]) -> Result<CleanSvg, SvgError> {
    if input.len() > MAX_SVG_BYTES {
        return Err(SvgError::TooLarge);
    }
    let text = std::str::from_utf8(input).map_err(|_| SvgError::Xml("not UTF-8".into()))?;
    sanitize(text.strip_prefix('\u{feff}').unwrap_or(text))
}

fn write_element(
    node: roxmltree::Node<'_, '_>,
    depth: usize,
    out: &mut String,
    report: &mut Report,
) -> Result<(), SvgError> {
    if depth > MAX_DEPTH {
        return Err(SvgError::TooDeep);
    }
    let tag = node.tag_name();
    let name = tag.name();
    let in_svg = tag.namespace() == Some(SVG_NS);
    if in_svg && UNWRAP.contains(&name) {
        return write_children(node, depth, out, report);
    }
    if !in_svg || !ELEMENTS.contains(&name) {
        report.removed_elements.push(name.to_string());
        return Ok(());
    }

    out.push('<');
    out.push_str(name);
    if depth == 0 {
        out.push_str(" xmlns=\"");
        out.push_str(SVG_NS);
        out.push('"');
    }
    for attr in node.attributes() {
        let aname = attr.name();
        let ans = attr.namespace();
        let value = attr.value();
        let is_href = aname == "href" && (ans.is_none() || ans == Some(XLINK_NS));
        let kept: Option<String> = if is_href {
            check_href(name, value)
        } else if ans.is_some() {
            // xml:space, foreign namespaces, xlink:title, ...
            None
        } else if aname == "style" {
            clean_style(value)
        } else if ATTRIBUTES.contains(&aname) && value_is_safe(value) {
            Some(value.to_string())
        } else {
            None
        };
        match kept {
            Some(v) => {
                out.push(' ');
                out.push_str(if is_href { "href" } else { aname });
                out.push_str("=\"");
                escape_into(&v, true, out);
                out.push('"');
            }
            None => report.removed_attributes.push(format!("{name}@{aname}")),
        }
    }
    if node.children().next().is_none() {
        out.push_str("/>");
        return Ok(());
    }
    out.push('>');
    write_children(node, depth, out, report)?;
    out.push_str("</");
    out.push_str(name);
    out.push('>');
    Ok(())
}

fn write_children(
    node: roxmltree::Node<'_, '_>,
    depth: usize,
    out: &mut String,
    report: &mut Report,
) -> Result<(), SvgError> {
    for child in node.children() {
        match child.node_type() {
            roxmltree::NodeType::Element => write_element(child, depth + 1, out, report)?,
            roxmltree::NodeType::Text => {
                if let Some(t) = child.text() {
                    escape_into(t, false, out);
                }
            }
            // Comments and processing instructions are dropped silently.
            _ => {}
        }
    }
    Ok(())
}

fn check_href(element: &str, value: &str) -> Option<String> {
    let v = value.trim();
    if let Some(id) = v.strip_prefix('#') {
        return (HREF_INTERNAL.contains(&element) && is_id(id)).then(|| v.to_string());
    }
    if element == "image" {
        for prefix in ["data:image/png;base64,", "data:image/jpeg;base64,"] {
            if let Some(payload) = v.strip_prefix(prefix) {
                let ok = !payload.is_empty()
                    && payload
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='));
                return ok.then(|| v.to_string());
            }
        }
    }
    None
}

fn is_id(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
}

/// Rejects values that could reach outside the document or run code.
fn value_is_safe(value: &str) -> bool {
    if value.len() > 1 << 20 || value.contains('\\') {
        // A backslash starts a CSS escape that could spell `url` or
        // `javascript` in disguise; no legitimate attribute needs one.
        return false;
    }
    let lower = value.to_ascii_lowercase();
    if lower.contains("javascript:")
        || lower.contains("vbscript:")
        || lower.contains("data:")
        || lower.contains("expression(")
        || lower.contains("@import")
        || lower.contains('<')
    {
        return false;
    }
    // Every url(...) must be an internal url(#id).
    let mut rest = lower.as_str();
    while let Some(pos) = rest.find("url(") {
        let after = &rest[pos + 4..];
        let Some(end) = after.find(')') else {
            return false;
        };
        let inner = after[..end].trim().trim_matches(['"', '\'']);
        match inner.strip_prefix('#') {
            Some(id) if is_id(id) => {}
            _ => return false,
        }
        rest = &after[end + 1..];
    }
    true
}

fn clean_style(value: &str) -> Option<String> {
    if !value_is_safe(value) {
        return None;
    }
    let mut out = String::new();
    for decl in value.split(';') {
        let Some((prop, val)) = decl.split_once(':') else {
            continue;
        };
        let prop = prop.trim().to_ascii_lowercase();
        let val = val.trim();
        if STYLE_PROPERTIES.contains(&prop.as_str()) && !val.is_empty() {
            let _ = write!(out, "{prop}:{val};");
        }
    }
    (!out.is_empty()).then_some(out)
}

fn escape_into(s: &str, attribute: bool, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            c if c.is_control() && !matches!(c, '\n' | '\t' | '\r') => {}
            c => out.push(c),
        }
    }
}
