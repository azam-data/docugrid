//! The LaTeX that report equations use, written as Office Math (OMML) so
//! Word shows an editable equation.
//!
//! This is a deliberately small converter: fractions, roots, scripts,
//! big operators, `\left … \right`, Greek letters, common symbols, upright
//! text and Data Pills (`{{Table[Column]}}`). Anything else is kept as
//! plain text inside the equation and the result is marked inexact, so the
//! export can say which equations need a look in Word.

use crate::esc;

/// An equation in OMML (the content of an `m:oMath`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Converted {
    pub xml: String,
    /// `false` when some LaTeX was not understood and kept as text.
    pub exact: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Cmd(String),
    /// `\text{…}` and friends: the command and its raw argument.
    Text(String),
    Open,
    Close,
    OpenOpt,
    CloseOpt,
    Sup,
    Sub,
    Amp,
    Char(char),
    Pill(String),
}

const TEXT_COMMANDS: [&str; 8] = [
    "text",
    "mathrm",
    "textrm",
    "textbf",
    "mathbf",
    "textit",
    "operatorname",
    "mbox",
];

fn tokenize(latex: &str, pill: &dyn Fn(&str) -> Option<String>) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = latex.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '{' if chars.get(i + 1) == Some(&'{') => {
                let rest: String = chars[i + 2..].iter().collect();
                if let Some(end) = rest.find("}}") {
                    let reference = rest[..end].trim().to_string();
                    let value = pill(&reference).ok_or(reference)?;
                    out.push(Tok::Pill(
                        value.chars().filter(|c| !c.is_control()).collect(),
                    ));
                    i += 2 + rest[..end].chars().count() + 2;
                } else {
                    out.push(Tok::Open);
                    i += 1;
                }
            }
            '{' => {
                out.push(Tok::Open);
                i += 1;
            }
            '}' => {
                out.push(Tok::Close);
                i += 1;
            }
            '[' => {
                out.push(Tok::OpenOpt);
                i += 1;
            }
            ']' => {
                out.push(Tok::CloseOpt);
                i += 1;
            }
            '^' => {
                out.push(Tok::Sup);
                i += 1;
            }
            '_' => {
                out.push(Tok::Sub);
                i += 1;
            }
            '&' => {
                out.push(Tok::Amp);
                i += 1;
            }
            '\\' => {
                let start = i + 1;
                let mut j = start;
                while j < chars.len() && chars[j].is_ascii_alphabetic() {
                    j += 1;
                }
                if j == start && j < chars.len() {
                    j += 1; // one-character command: \, \; \% \{ \\ ...
                }
                let name: String = chars[start..j].iter().collect();
                i = j;
                if TEXT_COMMANDS.contains(&name.as_str()) {
                    while i < chars.len() && chars[i].is_whitespace() {
                        i += 1;
                    }
                    if chars.get(i) == Some(&'{') {
                        let mut depth = 0usize;
                        let mut k = i;
                        let mut arg = String::new();
                        while k < chars.len() {
                            match chars[k] {
                                '{' => {
                                    if depth > 0 {
                                        arg.push('{');
                                    }
                                    depth += 1;
                                }
                                '}' => {
                                    depth -= 1;
                                    if depth == 0 {
                                        break;
                                    }
                                    arg.push('}');
                                }
                                ch => arg.push(ch),
                            }
                            k += 1;
                        }
                        i = k + 1;
                        out.push(Tok::Text(arg));
                        continue;
                    }
                }
                out.push(Tok::Cmd(name));
            }
            c if c.is_whitespace() => i += 1,
            c => {
                out.push(Tok::Char(c));
                i += 1;
            }
        }
    }
    Ok(out)
}

fn symbol(name: &str) -> Option<&'static str> {
    Some(match name {
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" | "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" | "vartheta" => "θ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "rho" => "ρ",
        "sigma" => "σ",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" | "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        "times" => "×",
        "cdot" => "⋅",
        "div" => "÷",
        "pm" => "±",
        "mp" => "∓",
        "le" | "leq" => "≤",
        "ge" | "geq" => "≥",
        "ne" | "neq" => "≠",
        "approx" => "≈",
        "equiv" => "≡",
        "sim" => "∼",
        "propto" => "∝",
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "to" | "rightarrow" => "→",
        "leftarrow" => "←",
        "Rightarrow" => "⇒",
        "Leftrightarrow" => "⇔",
        "in" => "∈",
        "notin" => "∉",
        "subset" => "⊂",
        "cup" => "∪",
        "cap" => "∩",
        "forall" => "∀",
        "exists" => "∃",
        "ldots" | "dots" => "…",
        "cdots" => "⋯",
        "prime" => "′",
        "degree" | "circ" => "∘",
        "%" => "%",
        "$" => "$",
        "#" => "#",
        "_" => "_",
        "{" => "{",
        "}" => "}",
        "|" => "‖",
        "," | ":" | ">" => "\u{2006}",
        ";" => "\u{2005}",
        " " => " ",
        "quad" => "\u{2003}",
        "qquad" => "\u{2003}\u{2003}",
        "!" => "",
        _ => return None,
    })
}

fn nary(name: &str) -> Option<(&'static str, bool)> {
    // (operator, limits above/below)
    Some(match name {
        "sum" => ("∑", true),
        "prod" => ("∏", true),
        "coprod" => ("∐", true),
        "bigcup" => ("⋃", true),
        "bigcap" => ("⋂", true),
        "int" => ("∫", false),
        "iint" => ("∬", false),
        "oint" => ("∮", false),
        _ => return None,
    })
}

const FUNCTIONS: [&str; 18] = [
    "sin", "cos", "tan", "cot", "sec", "csc", "log", "ln", "lg", "exp", "max", "min", "lim", "det",
    "sup", "inf", "arg", "gcd",
];

fn run(text: &str, upright: bool) -> String {
    if text.is_empty() {
        return String::new();
    }
    let style = if upright {
        "<m:rPr><m:sty m:val=\"p\"/></m:rPr>"
    } else {
        ""
    };
    format!(
        "<m:r>{style}<m:t xml:space=\"preserve\">{}</m:t></m:r>",
        esc(text)
    )
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
    exact: bool,
}

impl Parser {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        self.pos += 1;
        t
    }

    /// Atoms until a closing `}` / `]` (consumed), `\right` (not consumed)
    /// or the end.
    fn seq(&mut self, until_opt: bool) -> String {
        let mut out = String::new();
        loop {
            match self.peek() {
                None => break,
                Some(Tok::Close) if !until_opt => {
                    self.pos += 1;
                    break;
                }
                Some(Tok::CloseOpt) if until_opt => {
                    self.pos += 1;
                    break;
                }
                Some(Tok::Cmd(c)) if c == "right" => break,
                _ => out.push_str(&self.scripted()),
            }
        }
        out
    }

    /// One argument: a `{group}` or a single atom.
    fn arg(&mut self) -> String {
        if self.peek() == Some(&Tok::Open) {
            self.pos += 1;
            self.seq(false)
        } else {
            self.atom()
        }
    }

    fn scripts(&mut self) -> (Option<String>, Option<String>) {
        let mut sub = None;
        let mut sup = None;
        loop {
            match self.peek() {
                Some(Tok::Sub) if sub.is_none() => {
                    self.pos += 1;
                    sub = Some(self.arg());
                }
                Some(Tok::Sup) if sup.is_none() => {
                    self.pos += 1;
                    sup = Some(self.arg());
                }
                Some(Tok::Char('\'')) if sup.is_none() => {
                    self.pos += 1;
                    sup = Some(run("′", false));
                }
                _ => break,
            }
        }
        (sub, sup)
    }

    fn scripted(&mut self) -> String {
        // Big operators take their limits and the next term as body.
        if let Some(Tok::Cmd(c)) = self.peek()
            && let Some((op, under_over)) = nary(c)
        {
            self.pos += 1;
            let (sub, sup) = self.scripts();
            let body = if matches!(self.peek(), None | Some(Tok::Close | Tok::CloseOpt)) {
                String::new()
            } else {
                self.scripted()
            };
            let loc = if under_over { "undOvr" } else { "subSup" };
            let mut pr = format!("<m:chr m:val=\"{op}\"/><m:limLoc m:val=\"{loc}\"/>");
            if sub.is_none() {
                pr.push_str("<m:subHide m:val=\"1\"/>");
            }
            if sup.is_none() {
                pr.push_str("<m:supHide m:val=\"1\"/>");
            }
            return format!(
                "<m:nary><m:naryPr>{pr}</m:naryPr><m:sub>{}</m:sub><m:sup>{}</m:sup><m:e>{body}</m:e></m:nary>",
                sub.unwrap_or_default(),
                sup.unwrap_or_default()
            );
        }
        let base = if matches!(self.peek(), Some(Tok::Sub | Tok::Sup)) {
            String::new()
        } else {
            self.atom()
        };
        match self.scripts() {
            (None, None) => base,
            (Some(b), None) => {
                format!("<m:sSub><m:e>{base}</m:e><m:sub>{b}</m:sub></m:sSub>")
            }
            (None, Some(p)) => {
                format!("<m:sSup><m:e>{base}</m:e><m:sup>{p}</m:sup></m:sSup>")
            }
            (Some(b), Some(p)) => format!(
                "<m:sSubSup><m:e>{base}</m:e><m:sub>{b}</m:sub><m:sup>{p}</m:sup></m:sSubSup>"
            ),
        }
    }

    fn delimiter(&mut self) -> String {
        match self.next() {
            Some(Tok::Char('.')) => String::new(),
            Some(Tok::Char(c)) => c.to_string(),
            Some(Tok::OpenOpt) => "[".into(),
            Some(Tok::CloseOpt) => "]".into(),
            Some(Tok::Cmd(c)) => match c.as_str() {
                "{" | "lbrace" => "{".into(),
                "}" | "rbrace" => "}".into(),
                "|" | "Vert" => "‖".into(),
                "langle" => "⟨".into(),
                "rangle" => "⟩".into(),
                "lfloor" => "⌊".into(),
                "rfloor" => "⌋".into(),
                "lceil" => "⌈".into(),
                "rceil" => "⌉".into(),
                _ => {
                    self.exact = false;
                    String::new()
                }
            },
            _ => String::new(),
        }
    }

    #[allow(clippy::too_many_lines)]
    fn atom(&mut self) -> String {
        let Some(tok) = self.next() else {
            return String::new();
        };
        match tok {
            Tok::Open => self.seq(false),
            Tok::Close | Tok::Sup | Tok::Sub => String::new(),
            Tok::OpenOpt => run("[", false),
            Tok::CloseOpt => run("]", false),
            Tok::Amp => String::new(),
            Tok::Char(c) => run(&c.to_string(), !c.is_alphabetic()),
            Tok::Pill(v) | Tok::Text(v) => run(&v, true),
            Tok::Cmd(name) => match name.as_str() {
                "frac" | "dfrac" | "tfrac" | "cfrac" => {
                    let num = self.arg();
                    let den = self.arg();
                    format!("<m:f><m:num>{num}</m:num><m:den>{den}</m:den></m:f>")
                }
                "binom" => {
                    let top = self.arg();
                    let bottom = self.arg();
                    format!(
                        "<m:d><m:e><m:f><m:fPr><m:type m:val=\"noBar\"/></m:fPr><m:num>{top}</m:num><m:den>{bottom}</m:den></m:f></m:e></m:d>"
                    )
                }
                "sqrt" => {
                    let degree = if self.peek() == Some(&Tok::OpenOpt) {
                        self.pos += 1;
                        Some(self.seq(true))
                    } else {
                        None
                    };
                    let body = self.arg();
                    match degree {
                        Some(d) => format!("<m:rad><m:deg>{d}</m:deg><m:e>{body}</m:e></m:rad>"),
                        None => format!(
                            "<m:rad><m:radPr><m:degHide m:val=\"1\"/></m:radPr><m:deg/><m:e>{body}</m:e></m:rad>"
                        ),
                    }
                }
                "left" => {
                    let open = self.delimiter();
                    let body = self.seq(false);
                    let close = if self.peek() == Some(&Tok::Cmd("right".into())) {
                        self.pos += 1;
                        self.delimiter()
                    } else {
                        String::new()
                    };
                    format!(
                        "<m:d><m:dPr><m:begChr m:val=\"{}\"/><m:endChr m:val=\"{}\"/></m:dPr><m:e>{body}</m:e></m:d>",
                        esc(&open),
                        esc(&close)
                    )
                }
                "right" => {
                    self.delimiter();
                    String::new()
                }
                "overline" | "bar" => {
                    let body = self.arg();
                    format!(
                        "<m:bar><m:barPr><m:pos m:val=\"top\"/></m:barPr><m:e>{body}</m:e></m:bar>"
                    )
                }
                "hat" | "widehat" | "tilde" | "dot" | "vec" => {
                    let chr = match name.as_str() {
                        "tilde" => "\u{303}",
                        "dot" => "\u{307}",
                        "vec" => "\u{20D7}",
                        _ => "\u{302}",
                    };
                    let body = self.arg();
                    format!(
                        "<m:acc><m:accPr><m:chr m:val=\"{chr}\"/></m:accPr><m:e>{body}</m:e></m:acc>"
                    )
                }
                "begin" | "end" => {
                    // Environment names: the content is kept, its layout not.
                    let _ = self.arg();
                    if name == "begin" {
                        self.exact = false;
                    }
                    String::new()
                }
                "\\" => run("\u{2003}", false),
                "displaystyle" | "textstyle" | "limits" | "nolimits" => String::new(),
                f if FUNCTIONS.contains(&f) => run(f, true),
                other => {
                    if let Some(s) = symbol(other) {
                        run(s, true)
                    } else {
                        self.exact = false;
                        run(other, true)
                    }
                }
            },
        }
    }
}

/// Converts `latex` to OMML. `Err` holds a Data Pill reference that has
/// no value.
pub fn to_omml(latex: &str, pill: &dyn Fn(&str) -> Option<String>) -> Result<Converted, String> {
    let toks = tokenize(latex, pill)?;
    let mut p = Parser {
        toks,
        pos: 0,
        exact: true,
    };
    let mut xml = String::new();
    while p.pos < p.toks.len() {
        let before = p.pos;
        xml.push_str(&p.seq(false));
        if p.pos == before {
            // A stray `\right`.
            p.pos += 1;
        }
    }
    Ok(Converted {
        xml,
        exact: p.exact,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn conv(s: &str) -> Converted {
        to_omml(s, &|r| (r == "Capital[Tier1]").then(|| "1,250".to_string())).unwrap()
    }

    #[test]
    fn fractions_roots_and_scripts() {
        let c = conv(r"\frac{a+b}{\sqrt{x_1^2}}");
        assert!(c.exact);
        assert!(c.xml.starts_with("<m:f><m:num>"));
        assert!(c.xml.contains("<m:rad>"));
        assert!(
            c.xml
                .contains("<m:sSubSup><m:e><m:r><m:t xml:space=\"preserve\">x</m:t>")
        );
    }

    #[test]
    fn sums_take_limits_and_body() {
        let c = conv(r"\sum_{i=1}^{n} w_i r_i");
        assert!(c.xml.starts_with("<m:nary><m:naryPr><m:chr m:val=\"∑\"/>"));
        assert!(c.xml.contains("<m:sub>"));
        assert!(c.exact);
    }

    #[test]
    fn pills_text_and_unknowns() {
        let c = conv(r"\text{CAR} = \frac{ {{Capital[Tier1]}} }{\mathrm{RWA}} \times 100\%");
        assert!(c.xml.contains(">CAR<"));
        assert!(c.xml.contains(">1,250<"));
        assert!(c.xml.contains(">×<"));
        assert!(c.exact);
        assert!(!conv(r"\mathfrak{g}").exact);
        assert_eq!(
            to_omml("{{Nope[X]}}", &|_| None).unwrap_err(),
            "Nope[X]".to_string()
        );
    }

    #[test]
    fn left_right_and_escaping() {
        let c = conv(r"\left( a < b \right]");
        assert!(
            c.xml
                .contains("<m:begChr m:val=\"(\"/><m:endChr m:val=\"]\"/>")
        );
        assert!(c.xml.contains("&lt;"));
    }
}
