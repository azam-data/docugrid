//! One equation drawn by itself (Phase 13), for the box where it is
//! written: as the report shows it, before it is in the report.

use std::collections::BTreeMap;
use std::time::Duration;

use crate::compile::lit;
use crate::fonts::{FAMILIES, MATH_FAMILY};
use crate::job::{Job, JobOutput, Prepared, Runner};
use crate::math::{MathError, convert};
use crate::{TypesetError, unexpected};

/// Where an equation stands, which decides how large its parts are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum EquationPlace {
    /// On a line of its own.
    OwnLine,
    /// In a line of text.
    InText,
}

/// Size of the letters, a little larger than a report's.
const SIZE_PT: u8 = 15;

/// An equation that was read and can be drawn.
#[derive(Debug, Clone)]
pub struct EquationDrawing(Prepared);

impl EquationDrawing {
    /// Reads `latex`, with the values that `resolve` gives for its Data
    /// Pills.
    ///
    /// # Errors
    /// [`MathError`] when the equation is refused.
    pub fn new(
        latex: &str,
        place: EquationPlace,
        resolve: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Self, MathError> {
        let math = convert(latex, resolve)?;
        let fonts: Vec<String> = FAMILIES.iter().map(|f| lit(f)).collect();
        let markup = format!(
            "#import \"mitex/specs/mod.typ\": mitex-scope\n\
             #set page(width: auto, height: auto, margin: 3pt, fill: none)\n\
             #set text(size: {SIZE_PT}pt, lang: \"en\")\n\
             // In text, what is higher than a line would reach out of the page.\n\
             #set par(leading: 0pt)\n\
             #show math.equation: set text(font: ({}, {}))\n\
             #math.equation(block: {}, eval({}, mode: \"math\", scope: mitex-scope))\n",
            lit(MATH_FAMILY),
            fonts.join(", "),
            place == EquationPlace::OwnLine,
            lit(&math),
        );
        Ok(Self(Prepared {
            markup,
            files: BTreeMap::new(),
            fonts: Vec::new(),
            figures: Vec::new(),
            chunks: None,
        }))
    }

    /// The drawing, as SVG, no larger than the equation.
    ///
    /// # Errors
    /// [`TypesetError`] when it can't be laid out in `timeout`.
    pub fn svg(self, runner: &dyn Runner, timeout: Duration) -> Result<String, TypesetError> {
        let job = Job::Preview { max_pages: 1 };
        let JobOutput::Preview { pages, .. } = runner.run(self.0, &job, timeout)? else {
            return Err(unexpected());
        };
        pages.into_iter().next().ok_or_else(unexpected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LocalRunner;

    fn draw(latex: &str, place: EquationPlace) -> Result<String, String> {
        let value = |r: &str| (r == "Capital[Total]").then(|| "1,250.5".to_owned());
        EquationDrawing::new(latex, place, &value)
            .map_err(|e| e.to_string())?
            .svg(&LocalRunner, Duration::from_secs(60))
            .map_err(|e| e.to_string())
    }

    fn height(svg: &str) -> f64 {
        let from = svg.find("height=\"").expect("height") + 8;
        let end = svg[from..].find("pt").expect("points");
        svg[from..from + end].parse().expect("number")
    }

    /// Whatever a button of the equation box puts in (`equationmodel.js`),
    /// with the signs that stand for its empty boxes.
    #[test]
    fn everything_the_buttons_put_in_can_be_drawn() {
        for latex in [
            r"\frac{■}{□}",
            r"\sqrt{□}",
            r"\sqrt[□]{□}",
            r"{□}^{□}",
            r"x_{□}^{□}",
            r"{ {□}^{□}}^{□}",
            r"\sum_{□}^{□}{□}",
            r"\prod_{□}^{□}{□}",
            r"\int_{□}^{□}{□}",
            r"\left( {□} \right)",
            r"\left[ {□} \right]",
            r"\left\{ {□} \right\}",
            r"\left| {□} \right|",
            r"\begin{cases} {□} & \quad {□} \\ {□} & \quad {□} \end{cases}",
            r"\begin{matrix} {□} & {□} \end{matrix}",
            r"\begin{pmatrix} {□} & {□} \\ {□} & {□} \end{pmatrix}",
            r"\begin{bmatrix} {□} \\ {□} \end{bmatrix}",
            r"\begin{vmatrix} {□} & {□} \\ {□} & {□} \end{vmatrix}",
            r"\text{□}",
            r"\frac{ {{Capital[Total]}} }{2}",
            r"\alpha \beta \gamma \delta \epsilon \zeta \eta \theta \iota \kappa \lambda \mu \nu \xi \pi \rho \sigma \tau \upsilon \phi \chi \psi \omega",
            r"\Gamma \Delta \Theta \Lambda \Xi \Pi \Sigma \Upsilon \Phi \Psi \Omega",
            r"\times \div \pm \cdot \le \ge \ne \approx \to \infty \partial \in \% \ldots",
            // Signs that Typst has renamed (`mitex/specs/mod.typ`).
            r"A \cap B \bigcap \sqcap \Cap \left\langle x \right\rangle \angle \measuredangle \sphericalangle",
            r"+ \pm \oplus \bigoplus \boxplus - \mp \ominus \boxminus \hbar \mho",
            r"\times \otimes \bigotimes \boxtimes \ltimes \rtimes \leftthreetimes \rightthreetimes \divideontimes",
        ] {
            let svg =
                draw(latex, EquationPlace::OwnLine).unwrap_or_else(|e| panic!("{latex}: {e}"));
            assert!(svg.contains("<use"), "{latex}: nothing is drawn");
        }
    }

    #[test]
    fn a_drawing_is_as_large_as_the_equation() {
        let latex = r"\frac{a}{b}";
        let own = height(&draw(latex, EquationPlace::OwnLine).expect("drawn"));
        let text = height(&draw(latex, EquationPlace::InText).expect("drawn"));
        assert!(text < own && own < 60.0, "{text} {own}");
        // All of it: two small letters, the line and its edge.
        assert!(text > 20.0, "{text}");
    }

    #[test]
    fn what_a_report_refuses_is_not_drawn() {
        for bad in [r"\input{x}", r"\nosuchthing", "{{Missing[X]}}"] {
            assert!(draw(bad, EquationPlace::OwnLine).is_err(), "{bad}");
        }
    }
}
