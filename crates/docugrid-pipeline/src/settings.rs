//! Steps that read a document's settings (Phase MD). The data engine knows
//! nothing of settings: their values are put in the steps before each run.

use std::collections::BTreeSet;

use crate::{Condition, DataQueries, Expr, Pipeline, Step, Value};

impl DataQueries {
    /// These queries with each setting that a step reads replaced by the
    /// value that `value_of` its name gives. One without a value stays, and
    /// is refused by name when the view runs.
    #[must_use]
    pub fn with_settings(&self, value_of: impl Fn(&str) -> Option<Value>) -> Self {
        let mut queries = self.clone();
        let mut fill = |e: &mut Expr| {
            if let Expr::Setting { name } = e
                && let Some(value) = value_of(name.as_str())
            {
                *e = Expr::Literal { value };
            }
        };
        let steps = queries.pipelines.iter_mut().flat_map(|p| &mut p.steps);
        steps.for_each(|s| s.each_expr(&mut fill));
        queries
    }
}

impl Pipeline {
    /// The settings that its own steps read, as written there; steps
    /// switched off read none.
    #[must_use]
    pub fn settings_read(&self) -> BTreeSet<String> {
        let mut names = BTreeSet::new();
        for (i, step) in self.steps.iter().enumerate() {
            if !self.off.contains(&i) {
                // The one walk over a step's formulas is for changing them.
                step.clone().each_expr(&mut |e| {
                    if let Expr::Setting { name } = e {
                        names.insert(name.as_str().to_owned());
                    }
                });
            }
        }
        names
    }
}

impl Step {
    fn each_expr(&mut self, f: &mut impl FnMut(&mut Expr)) {
        match self {
            Self::Filter { condition } => condition.each_expr(f),
            Self::CalculatedColumn { expr, .. } => expr.each_expr(f),
            _ => {}
        }
    }
}

impl Condition {
    fn each_expr(&mut self, f: &mut impl FnMut(&mut Expr)) {
        match self {
            Self::All { conditions } | Self::Any { conditions } => {
                conditions.iter_mut().for_each(|c| c.each_expr(f));
            }
            Self::Not { condition } => condition.each_expr(f),
            Self::Compare { left, right, .. } => {
                left.each_expr(f);
                right.each_expr(f);
            }
            Self::IsNull { expr, .. } | Self::In { expr, .. } | Self::Text { expr, .. } => {
                expr.each_expr(f);
            }
        }
    }
}

impl Expr {
    pub(crate) fn each_expr(&mut self, f: &mut impl FnMut(&mut Expr)) {
        f(self);
        match self {
            Self::Column { .. } | Self::Literal { .. } | Self::Setting { .. } => {}
            Self::Binary { left, right, .. } => {
                left.each_expr(f);
                right.each_expr(f);
            }
            Self::Negate { expr } => expr.each_expr(f),
            Self::Call { args, .. } => args.iter_mut().for_each(|a| a.each_expr(f)),
            Self::Case { when, otherwise } => {
                for branch in when {
                    branch.condition.each_expr(f);
                    branch.then.each_expr(f);
                }
                if let Some(e) = otherwise {
                    e.each_expr(f);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use crate::{DataQueries, Id, Limits, PipelineError, Value, compile, steptext};
    use serde_json::json;

    fn queries() -> DataQueries {
        let setting = json!({"kind":"setting","name":"Period"});
        let filter = json!({"op":"filter","condition":
            {"kind":"compare","left":{"kind":"column","name":"Period"},"op":"eq","right":setting}});
        let column = json!({"op":"calculated_column","name":"For","expr":
            {"kind":"call","function":"concat","args":[{"kind":"setting","name":"Branch"}]}});
        let json = json!({
            "version": 1,
            "sources": [{"id":"src","display_name":"Sales","kind":{"type":"clipboard"}}],
            "pipelines": [{"id":"v","input":{"source":"src"},"steps":[filter, column],"off":[1]}],
        });
        DataQueries::from_json(json.to_string().as_bytes(), &Limits::default()).unwrap()
    }

    #[test]
    fn settings_become_values_before_a_view_runs() {
        let mut q = queries();
        let v = Id::new("v").unwrap();
        let read: Vec<String> = q.pipelines[0].settings_read().into_iter().collect();
        assert_eq!(read, ["Period"], "a step switched off reads nothing");
        let run = |q: &DataQueries| compile(q, &v, &Limits::default());
        assert_eq!(
            run(&q).unwrap_err(),
            PipelineError::Setting("Period".into())
        );
        let filled = q.with_settings(|name| (name == "Period").then(|| Value::Text("Q4".into())));
        assert_eq!(run(&filled).unwrap().params, [Value::Text("Q4".into())]);
        q.pipelines[0].off.clear();
        assert_eq!(q.pipelines[0].settings_read().len(), 2);
    }

    #[test]
    fn step_text_names_a_setting() {
        let steps = queries().pipelines.remove(0).steps;
        let text = steptext::steps_to_text(&steps, &[], &[]).unwrap();
        assert!(text.contains("SETTING('Period')"), "{text}");
        let read = |text: &str| steptext::steps_from_text(text, &[], &Limits::default());
        assert_eq!(read(&text).unwrap().steps, steps);
        for bad in ["FILTER a = SETTING();", "FILTER a = SETTING(b);"] {
            assert!(read(bad).is_err(), "{bad}");
        }
    }
}
