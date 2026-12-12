//! LaTeX math through MiTeX (blueprint §6 "Reactive LaTeX Math").
//!
//! 1. Data Pills written as `{{Table[Column]}}` or `{{Sheet!C2}}` are
//!    replaced by their current value (escaped for LaTeX) **before**
//!    conversion, so a value can never become a LaTeX command.
//! 2. Commands that read files, run code or reach outside the equation are
//!    refused up front (`\input`, `\include`, `\includegraphics`, `\href`,
//!    `\url`, `\def`, `\newcommand`, `\write`, `\vspace`/`\hspace`/
//!    `\raisebox`, whose Typst handlers evaluate their argument as code, …).
//! 3. `mitex` converts the LaTeX to Typst math source.
//! 4. The converted source is checked: the only code it may contain is the
//!    `#textmath[...]` wrapper MiTeX uses for `\text{}`. Anything else (for
//!    example `#image(...)`) is refused.
//!
//! The result is evaluated by Typst in math mode with the vendored MiTeX
//! scope, inside the same sandboxed world as the rest of the document.

/// Longest LaTeX source accepted for one equation.
pub const MAX_LATEX_BYTES: usize = 16 * 1024;
/// Deepest `{` nesting accepted.
pub const MAX_BRACE_DEPTH: usize = 32;

/// Why an equation was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MathError {
    #[error("equation is too long")]
    TooLong,
    #[error("equation nests too deeply")]
    TooDeep,
    #[error("\\{0} is not allowed in equations")]
    Forbidden(String),
    #[error("data value {{{{{0}}}}} has no value")]
    BrokenPill(String),
    #[error("equation could not be read: {0}")]
    Latex(String),
    #[error("equation uses an unsupported construct")]
    Unsafe,
}

const FORBIDDEN: &[&str] = &[
    "input",
    "include",
    "includegraphics",
    "includeonly",
    "openin",
    "openout",
    "read",
    "write",
    "immediate",
    "href",
    "url",
    "def",
    "edef",
    "gdef",
    "xdef",
    "let",
    "newcommand",
    "renewcommand",
    "providecommand",
    "DeclareMathOperator",
    "csname",
    "catcode",
    "special",
    "vspace",
    "hspace",
    "raisebox",
    "verb",
    "loop",
    "repeat",
];

/// Replaces `{{reference}}` with the resolved value.
///
/// # Errors
/// [`MathError::BrokenPill`] for a reference `resolve` cannot answer.
pub fn resolve_pills(
    latex: &str,
    resolve: &dyn Fn(&str) -> Option<String>,
) -> Result<String, MathError> {
    let mut out = String::with_capacity(latex.len());
    let mut rest = latex;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else {
            out.push_str(&rest[start..]);
            return Ok(out);
        };
        let reference = after[..end].trim();
        let value = resolve(reference).ok_or_else(|| MathError::BrokenPill(reference.into()))?;
        out.push_str(&latex_value(&value));
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// A value as LaTeX: plain numbers stay numbers, anything else is text with
/// every special character escaped.
fn latex_value(value: &str) -> String {
    let numeric = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+'));
    if numeric {
        return format!("{{{value}}}");
    }
    let mut s = String::from("\\text{");
    for c in value.chars() {
        match c {
            '\\' => s.push_str("\\textbackslash "),
            '{' | '}' | '%' | '$' | '&' | '#' | '_' => {
                s.push('\\');
                s.push(c);
            }
            '^' => s.push_str("\\^{}"),
            '~' => s.push_str("\\~{}"),
            c if c.is_control() => {}
            c => s.push(c),
        }
    }
    s.push('}');
    s
}

fn check_latex(latex: &str) -> Result<(), MathError> {
    if latex.len() > MAX_LATEX_BYTES {
        return Err(MathError::TooLong);
    }
    let mut depth = 0usize;
    let mut chars = latex.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '{' => {
                depth += 1;
                if depth > MAX_BRACE_DEPTH {
                    return Err(MathError::TooDeep);
                }
            }
            '}' => depth = depth.saturating_sub(1),
            '\\' => {
                let name: String = latex[i + 1..]
                    .chars()
                    .take_while(char::is_ascii_alphabetic)
                    .collect();
                if FORBIDDEN.contains(&name.as_str()) {
                    return Err(MathError::Forbidden(name));
                }
                // Skip an escaped character such as \{ or \\.
                if name.is_empty() {
                    chars.next();
                }
            }
            c if c.is_control() && !matches!(c, '\n' | '\t' | '\r') => {
                return Err(MathError::Unsafe);
            }
            _ => {}
        }
    }
    Ok(())
}

/// Checks converted Typst math: the only `#` allowed opens `#textmath[`.
fn check_converted(typst: &str) -> Result<(), MathError> {
    let bytes = typst.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\\' => i += 2,
            b'#' => {
                if !typst[i..].starts_with("#textmath[") {
                    return Err(MathError::Unsafe);
                }
                i += 1;
            }
            b'"' => {
                // Raw strings in math evaluate to text; they never run code,
                // but nothing MiTeX emits needs them.
                return Err(MathError::Unsafe);
            }
            _ => i += 1,
        }
    }
    Ok(())
}

/// LaTeX (with Data Pills) to checked Typst math source.
///
/// # Errors
/// [`MathError`] when the equation is refused.
pub fn convert(
    latex: &str,
    resolve: &dyn Fn(&str) -> Option<String>,
) -> Result<String, MathError> {
    let latex = resolve_pills(latex, resolve)?;
    check_latex(&latex)?;
    let typst = mitex::convert_math(&latex, None).map_err(|e| MathError::Latex(e.to_string()))?;
    check_converted(&typst)?;
    Ok(typst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<String> {
        None
    }

    #[test]
    fn converts_ordinary_math() {
        let t = convert(r"\frac{a+b}{c} = \sqrt{x^2} \alpha", &none).expect("ok");
        assert!(t.contains("frac("));
        let t = convert(r"\text{CAR} = \frac{\text{Tier 1}}{\text{RWA}}", &none).expect("ok");
        assert!(t.contains("#textmath["));
    }

    #[test]
    fn refuses_file_and_code_commands() {
        for bad in [
            r"\includegraphics{/etc/passwd}",
            r"\input{C:/secret.tex}",
            r"\href{file:///c:/x}{y}",
            r"\def\x{1}",
            r"\vspace{while true {}}",
            r"\hspace{read('/etc/passwd')}",
            r"\raisebox{1pt}{x}",
        ] {
            assert!(convert(bad, &none).is_err(), "{bad}");
        }
        assert!(convert(&"{".repeat(40), &none).is_err());
        assert!(convert(&"x".repeat(MAX_LATEX_BYTES + 1), &none).is_err());
    }

    #[test]
    fn typst_code_in_latex_stays_text() {
        for s in [r"#while true {}", r"x \text{#panic()} y", r#"\text{"); panic("}"#] {
            match convert(s, &none) {
                Ok(t) => assert!(check_converted(&t).is_ok()),
                Err(_) => {}
            }
        }
    }

    #[test]
    fn pills_are_resolved_and_escaped() {
        let r = |s: &str| match s {
            "Capital[TierTotal]" => Some("1,250.5".to_string()),
            "Summary!C2" => Some("14.8%".to_string()),
            "Evil[X]" => Some(r"}\input{x}#".to_string()),
            _ => None,
        };
        let l = resolve_pills(r"\frac{ {{Capital[TierTotal]}} }{2} = {{Summary!C2}}", &r).expect("ok");
        assert_eq!(l, r"\frac{ {1,250.5} }{2} = \text{14.8\%}");
        let l = resolve_pills("{{Evil[X]}}", &r).expect("ok");
        assert!(convert(&l, &|_| None).is_ok(), "{l}");
        assert!(matches!(
            resolve_pills("{{Missing[X]}}", &r),
            Err(MathError::BrokenPill(_))
        ));
    }
}
