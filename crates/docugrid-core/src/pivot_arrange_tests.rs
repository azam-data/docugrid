#![allow(clippy::unwrap_used)]
use super::*;
use docugrid_pipeline::Aggregate;

fn columns() -> Vec<Column> {
    [
        ("Branch", Holds::Text),
        ("Month", Holds::Text),
        ("Date", Holds::Dates),
        ("Amount", Holds::Numbers),
        ("Share by month", Holds::Numbers),
    ]
    .map(|(c, h)| (column_name(c).unwrap(), h))
    .to_vec()
}

fn names(all: &[&str]) -> Vec<ColumnName> {
    all.iter().map(|c| column_name(c).unwrap()).collect()
}

fn values() -> Vec<PivotSummary> {
    let of = |function, column: Option<&str>| PivotSummary {
        column: column.map(|c| column_name(c).unwrap()),
        function,
        format: None,
        show: None,
    };
    vec![
        of(Aggregate::Sum, Some("Amount")),
        of(Aggregate::Count, None),
    ]
}

#[test]
fn a_grouping_is_read_and_written_back() {
    let read =
        |t: &str| Grouping::read(t, &columns()).map(|g| g.map(|g| g.name().unwrap().to_string()));
    for (text, name) in [
        ("date BY Month", "Date by month"),
        ("Date by month name", "Date by month name"),
        ("Date by week", "Date by week"),
        ("Month by year", "Month by year"),
        ("Amount by 1 lakh", "Amount by 100000"),
        ("Amount by 1,00,000", "Amount by 100000"),
        ("Amount by 0.25", "Amount by 0.25"),
        (
            "Amount by 0, 100,000, 5 lakh",
            "Amount by 0, 100000, 500000",
        ),
        ("Amount by 0,100,500", "Amount by 0, 100, 500"),
        ("Share by month by 10", "Share by month by 10"),
    ] {
        assert_eq!(read(text).unwrap().as_deref(), Some(name), "{text}");
        assert_eq!(
            read(name).unwrap().as_deref(),
            Some(name),
            "read back: {name}"
        );
    }
    assert_eq!(read("Branch").unwrap(), None);
    assert_eq!(read("Region by month").unwrap(), None);
    for (text, said) in [
        (
            "Date by decade",
            "Ways: year, quarter, month, month name, week, day.",
        ),
        ("Date by 10", "doesn't hold numbers"),
        ("Amount by month", "holds numbers, so it has no month"),
        ("Amount by 0", "above 0"),
        ("Amount by 5, 1", "from small to large"),
        ("Amount by size", "Give the size of its ranges"),
    ] {
        let e = read(text).unwrap_err();
        assert!(e.contains(said), "{text}: {e}");
    }
}

#[test]
fn a_cell_goes_in_its_group() {
    let of = |g: &str, v: CalcValue| {
        let g = Grouping::read(g, &columns()).unwrap().unwrap();
        g.step().unwrap();
        text_of(&g.of(&v))
    };
    let date = |t: &str| CalcValue::Text(t.to_owned());
    for (g, v, label) in [
        ("Date by year", "2026-02-07", "2026"),
        ("Date by quarter", "2026-12-31", "2026 Q4"),
        ("Date by month", "2026-02-07", "Feb 2026"),
        ("Date by month name", "2026-02-07", "Feb"),
        // 2026-02-07 is a Saturday, 2026-03-01 a Sunday.
        ("Date by week", "2026-02-07", "2026-02-01"),
        ("Date by week", "2026-03-01", "2026-03-01"),
        ("Date by week", "2027-01-02", "2026-12-27"),
        ("Date by week", "2024-03-02", "2024-02-25"),
        ("Date by day", "2026-02-07", "2026-02-07"),
        ("Date by month", "soon", ""),
    ] {
        assert_eq!(of(g, date(v)), label, "{g} {v}");
    }
    for (g, n, label) in [
        ("Amount by 1000", 1000.0, "1,000 to 2,000"),
        ("Amount by 0, 1000, 5000", -1.0, "Below 0"),
        ("Amount by 0, 1000, 5000", 1000.0, "1,000 to 5,000"),
        ("Amount by 0, 1000, 5000", 5000.0, "5,000 and above"),
    ] {
        assert_eq!(of(g, CalcValue::Number(n)), label, "{g} {n}");
    }
    assert_eq!(of("Amount by 10", CalcValue::Empty), "");
}

fn text_of(v: &CalcValue) -> String {
    match v {
        CalcValue::Number(n) => n.to_string(),
        CalcValue::Text(t) => t.clone(),
        _ => String::new(),
    }
}

#[test]
fn an_order_is_read_and_written_back() {
    let (rows, cols) = (names(&["Branch", "Date by month"]), names(&["Month"]));
    let read = |t: &str| read_order(t, &rows, &cols, &values());
    for (text, back, summary, descending) in [
        (
            "branch by sum of amount",
            "Branch by Sum of Amount",
            Some(1),
            true,
        ),
        (
            "Branch by Count smallest first",
            "Branch by Count, smallest first",
            Some(2),
            false,
        ),
        (
            "Branch by Count, ascending",
            "Branch by Count, smallest first",
            Some(2),
            false,
        ),
        (
            "Date by month by Count",
            "Date by month by Count",
            Some(2),
            true,
        ),
        (
            "Date by month descending",
            "Date by month descending",
            None,
            true,
        ),
        ("month Descending", "Month descending", None, true),
        ("Month", "Month ascending", None, false),
    ] {
        let o = read(text).unwrap();
        assert_eq!(
            (o.text.as_str(), o.summary, o.descending),
            (back, summary, descending)
        );
        assert_eq!(read(&o.text).unwrap(), o);
    }
    for (text, said) in [
        (
            "Branch by Average of Amount",
            "No value called Average of Amount. Values here: Sum of Amount, Count.",
        ),
        (
            "Region by Count",
            "Fields here: Branch, Date by month, Month.",
        ),
        ("Month by Count", "Month is in columns"),
    ] {
        let e = read(text).unwrap_err();
        assert!(e.contains(said), "{text}: {e}");
    }
}

#[test]
fn a_condition_is_read_and_written_back() {
    let rows = names(&["Branch"]);
    let read = |t: &str| read_condition(t, &columns(), &rows, &values());
    for (text, back) in [
        (
            "branch TOP 10 by sum of amount",
            "Branch top 10 by Sum of Amount",
        ),
        ("Branch bottom 3 by Count", "Branch bottom 3 by Count"),
        (
            "Branch where Sum of Amount > 1 lakh",
            "Branch where Sum of Amount > 100000",
        ),
        (
            "Branch where Count between 2 and 5",
            "Branch where Count between 2 and 5",
        ),
        ("Branch where Count != 2", "Branch where Count <> 2"),
        ("Branch starts with 'Dh'", "Branch begins with Dh"),
        ("Branch does not contain hub", "Branch does not contain hub"),
        ("Branch is not Dhaka", "Branch <> Dhaka"),
        ("Month = Jan", "Month = Jan"),
        ("Amount >= 1,000", "Amount >= 1000"),
        ("Amount between 1 and 5.5", "Amount between 1 and 5.5"),
        ("Date < 2026-02-01", "Date < 2026-02-01"),
        ("Share by month > 3", "Share by month > 3"),
    ] {
        let kept = read(text).unwrap();
        assert_eq!(kept.text, back, "{text}");
        assert_eq!(read(&kept.text).unwrap(), kept, "read back: {back}");
    }
    for (text, said) in [
        ("Region contains x", "Columns here: Branch, Month, Date"),
        ("Branch", "starts with no column"),
        ("Branch likes Dhaka", "is no condition here. Ways:"),
        (
            "Month top 3 by Count",
            "Month isn't in rows. In rows: Branch.",
        ),
        (
            "Branch top 3",
            "by which value? Values here: Sum of Amount, Count.",
        ),
        ("Branch top many by Count", "give how many to keep"),
        (
            "Branch where Average of Amount > 3",
            "No value called Average of Amount. Values here",
        ),
        ("Branch where Count > many", "many is no number"),
        ("Branch where Count", "compare it with a number"),
        ("Month > Jan", "only goes by the alphabet"),
        ("Date > Jan", "Write it as 2026-01-31"),
        ("Amount > lots", "holds numbers, and lots is none"),
    ] {
        let e = read(text).unwrap_err();
        assert!(e.contains(said), "{text}: {e}");
    }
    let g = grouping_in("Date by year >= 2024", &columns())
        .unwrap()
        .unwrap();
    assert_eq!(g.name().unwrap().as_str(), "Date by year");
    assert!(
        grouping_in("Branch top 3 by Count", &columns())
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_row_passes_what_the_step_keeps() {
    let test = |t: &str| match read_condition(t, &columns(), &[], &values()).unwrap().what {
        KeptBy::Rows { test, .. } => test,
        KeptBy::Summary { .. } => unreachable!(),
    };
    let text = |t: &str| CalcValue::Text(t.to_owned());
    for (cell, t, kept) in [
        (text("Dhaka"), "Branch contains HAK", true),
        (text("Dhaka"), "Branch does not contain hak", false),
        (CalcValue::Empty, "Branch does not contain hak", true),
        (CalcValue::Empty, "Branch <> Dhaka", true),
        (CalcValue::Empty, "Branch contains a", false),
        (CalcValue::Number(5.0), "Amount between 1 and 5", true),
        (CalcValue::Number(5.0), "Amount < 5", false),
        (text("2026-02-01"), "Date >= 2026-02-01", true),
    ] {
        assert_eq!(passes(&cell, &test(t)), kept, "{t}");
    }
}

#[test]
fn labels_go_by_the_calendar_or_their_ranges() {
    let sorted = |labels: &[&str], by, last| {
        let mut l: Vec<String> = labels.iter().map(|l| (*l).to_owned()).collect();
        l.sort_by(|a, b| compare_labels(a, b, by, last));
        l.join("; ")
    };
    assert!(are_months(["Feb", "", "Jan"]) && !are_months([""]) && !are_months(["Jan", "Hub"]));
    assert_eq!(
        sorted(
            &["Feb 2026", "Dec 2025", "Jan 2026"],
            OrderBy::Calendar,
            false
        ),
        "Dec 2025; Jan 2026; Feb 2026"
    );
    assert_eq!(
        sorted(&["Jan", "Hub", "Mar", "Feb"], OrderBy::Calendar, true),
        "Mar; Feb; Jan; Hub"
    );
    assert_eq!(
        sorted(
            &["1,000 to 2,000", "500 to 600", "Below 0", "0 to 100"],
            OrderBy::Ranges,
            false
        ),
        "Below 0; 0 to 100; 500 to 600; 1,000 to 2,000"
    );
    assert_eq!(sorted(&["10", "9", "8"], OrderBy::Label, true), "10; 9; 8");
}

/// The steps that groupings and conditions make are ones that the data engine
/// takes. `DG_SHOW_SQL=dir` writes each query out, to be tried in a database.
#[test]
fn the_steps_compile() {
    use docugrid_pipeline::{DataQueries, Id, Limits, compile};
    let mut all = Vec::new();
    for by in [
        "Date by year",
        "Date by quarter",
        "Date by month",
        "Date by month name",
        "Date by week",
        "Date by day",
        "Amount by 100000",
        "Amount by 0.25",
        "Amount by 0, 100000, 500000",
    ] {
        let g = Grouping::read(by, &columns()).unwrap().unwrap();
        let arrange = serde_json::json!({"order": [{"field": by, "by": g.order()}]});
        all.push(serde_json::json!([
            g.step().unwrap(),
            {"op": "group", "by": [by], "totals": "grand", "arrange": arrange,
             "aggregates": [{"name": "N", "function": "count"}]}
        ]));
    }
    for c in [
        "Branch contains a",
        "Branch does not contain a",
        "Branch <> Dhaka",
        "Date >= 2026-01-04",
        "Amount between 1 and 100000",
    ] {
        let KeptBy::Rows { column, test } = read_condition(c, &columns(), &[], &[]).unwrap().what
        else {
            unreachable!()
        };
        let holds = columns().iter().find(|(n, _)| *n == column).unwrap().1;
        all.push(serde_json::json!([row_step(&column, holds, &test)]));
    }
    for (i, steps) in all.iter().enumerate() {
        let q = serde_json::json!({"version": 1,
            "sources": [{"id": "a", "display_name": "A", "kind": {"type": "clipboard"}}],
            "pipelines": [{"id": "p", "input": {"source": "a"}, "steps": steps}]});
        let q = DataQueries::from_json(q.to_string().as_bytes(), &Limits::default()).unwrap();
        let c = compile(&q, &Id::new("p").unwrap(), &Limits::default()).unwrap();
        if let Ok(dir) = std::env::var("DG_SHOW_SQL") {
            let params = serde_json::to_string(&c.params).unwrap();
            let text = format!("-- {steps}\n{}\n{params}\n", c.sql);
            std::fs::write(format!("{dir}/q{i}.sql"), text).unwrap();
        }
    }
}
