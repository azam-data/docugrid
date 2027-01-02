//! Pivot tables without the window: how a script or an agent makes and
//! changes one on the sample report, by the names that `outline` shows. Those
//! that need the data engine run where it is built, as on CI.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;

use docugrid_core::{FileKind, Host, Session, SessionConfig};
use serde_json::{Value, json};

const SAMPLE: &str = include_str!("../../../docs/samples/gaps-4-9-outline.jsonl");

struct NoDialogs;

impl Host for NoDialogs {
    fn pick_open(&mut self, _: FileKind) -> Option<PathBuf> {
        None
    }
    fn pick_save(&mut self, _: FileKind, _: &str) -> Option<PathBuf> {
        None
    }
    fn open_link(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

type App = Session<NoDialogs>;

fn call(s: &mut App, req: &Value) -> Value {
    serde_json::from_str(&s.call(&req.to_string())).unwrap()
}

fn ok(s: &mut App, req: &Value) -> Value {
    let r = call(s, req);
    assert_ne!(r["kind"], "error", "{req}: {r}");
    r
}

fn data(s: &mut App) -> Value {
    ok(s, &json!({"cmd": "data_state"}))
}

/// The reason why `req` is refused; the Data panel must stay as it was.
fn refused(s: &mut App, req: &Value) -> String {
    let before = data(s);
    let r = call(s, req);
    assert_eq!(r["kind"], "error", "{req}: {r}");
    assert_eq!(data(s), before, "{req}");
    r["message"].as_str().unwrap().to_owned()
}

/// The data engine, when it is built beside the tests.
fn engine() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = format!("docugrid-dataworker{}", std::env::consts::EXE_SUFFIX);
    let engine = exe.parent()?.parent()?.join(name);
    engine.exists().then_some(engine)
}

/// The sample report with a table of sales.
fn sample() -> App {
    let config = SessionConfig {
        layout_in_app: Some(docugrid_core::layout_in_app()),
        crash_guard: false,
        worker_exe: engine(),
        ..SessionConfig::default()
    };
    let mut s = Session::new(NoDialogs, config).unwrap();
    for line in SAMPLE.lines() {
        let req: Value = serde_json::from_str(line).unwrap();
        if req["cmd"] != "save_as" && req["cmd"] != "outline" {
            ok(&mut s, &req);
        }
    }
    let html = "<table><tr><th>Branch<th>Month<th>Amount\
        <tr><td>Dhaka<td>Jan<td>10<tr><td>Dhaka<td>Feb<td>20<tr><td>Sylhet<td>Jan<td>5</table>";
    let r = ok(&mut s, &json!({"cmd": "paste", "html": html}));
    let name = &r["blocks"][0]["content"]["table"];
    ok(
        &mut s,
        &json!({"cmd": "calc_rename_table", "table": name, "name": "Sales"}),
    );
    s
}

/// What the pivot table called `name` shows.
fn rows(s: &mut App, view: &Value) -> Value {
    let r = ok(s, &json!({"cmd": "data_preview", "pipeline": view}));
    json!([r["columns"], r["rows"]])
}

#[test]
fn the_columns_to_use_are_listed_and_nothing_changes() {
    let mut s = sample();
    let before = data(&mut s);
    let r = ok(&mut s, &json!({"cmd": "pivot_fields", "from": "sales"}));
    let fields: Vec<(&Value, &Value)> = r["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| (&f["name"], &f["number"]))
        .collect();
    assert_eq!(
        json!(fields),
        json!([["Branch", false], ["Month", false], ["Amount", true]])
    );
    assert_eq!(data(&mut s), before);

    let said = refused(&mut s, &json!({"cmd": "pivot_fields", "from": "Deposits"}));
    assert!(
        said.starts_with("No table or view called Deposits. Here: "),
        "{said}"
    );
    assert!(said.contains("Sales"), "{said}");
    let said = refused(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Deposits", "rows": ["Branch"]}),
    );
    assert!(said.contains("Sales"), "{said}");
    let said = refused(&mut s, &json!({"cmd": "change_pivot", "pivot": "Sales"}));
    assert_eq!(
        said,
        "No pivot table called Sales. There are none here yet."
    );
}

#[test]
fn a_pivot_table_is_made_changed_and_undone_by_name() {
    if engine().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = sample();
    let before = data(&mut s);
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "By branch", "rows": ["branch"],
            "values": ["Sum of Amount", "Count"], "totals": "grand"}),
    );
    assert_eq!(
        r["columns"],
        json!(["Branch", "Sum of Amount", "Count"]),
        "{r}"
    );
    assert_eq!(r["sql_name"], "by_branch");
    let view = r["view"].clone();
    assert_eq!(
        rows(&mut s, &view)[1],
        json!([
            ["Dhaka", "30", "2"],
            ["Sylhet", "5", "1"],
            ["Total", "35", "3"]
        ])
    );

    // The source it needed and the view: one undo step.
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(data(&mut s), before);
    ok(&mut s, &json!({"cmd": "redo"}));

    // What is left out stays: the rows and the sum.
    let r = ok(
        &mut s,
        &json!({"cmd": "change_pivot", "pivot": "By branch", "columns": ["Month"], "values": ["Amount"]}),
    );
    assert_eq!(r["columns"], json!(["Branch", "Jan", "Feb"]), "{r}");
    assert_eq!(
        rows(&mut s, &view)[1],
        json!([
            ["Dhaka", "10", "20"],
            ["Sylhet", "5", null],
            ["Total", "15", "20"]
        ])
    );
    let r = ok(
        &mut s,
        &json!({"cmd": "change_pivot", "pivot": "by_branch", "name": "January", "columns": [],
            "filters": [{"column": "Month", "keep": ["Jan"]}], "totals": "none"}),
    );
    assert_eq!((&r["name"], &r["view"]), (&json!("January"), &view));
    assert_eq!(
        rows(&mut s, &view)[1],
        json!([["Dhaka", "10"], ["Sylhet", "5"]])
    );
    let layout = data(&mut s)["pipelines"]
        .as_array()
        .unwrap()
        .last()
        .unwrap()["pivot"]
        .clone();
    assert_eq!(
        layout["filters"][0]["keep"],
        json!(["Jan"]),
        "Edit pivot opens it: {layout}"
    );
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(rows(&mut s, &view)[0], json!(["Branch", "Jan", "Feb"]));

    // It goes into the report as a table.
    ok(
        &mut s,
        &json!({"cmd": "data_send_to_calc", "pipeline": view, "table": "Branches"}),
    );
    let r = ok(&mut s, &json!({"cmd": "outline", "table": "Branches"}));
    // Two branches and the Total row.
    assert_eq!(r["tables"][0]["rows"], 3);
}

#[test]
fn the_values_to_filter_by_are_listed() {
    if engine().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = sample();
    let before = data(&mut s);
    let ask = json!({"cmd": "pivot_fields", "from": "Sales", "values_of": "branch"});
    let r = ok(&mut s, &ask);
    assert_eq!(r["values"], json!(["Dhaka", "Sylhet"]), "{r}");
    assert_eq!(data(&mut s), before);
    let ask = json!({"cmd": "pivot_fields", "from": "Sales", "values_of": "Region"});
    assert_eq!(
        refused(&mut s, &ask),
        "No column called Region. Columns here: Branch, Month, Amount."
    );
}

#[test]
fn an_unclear_pivot_table_changes_nothing_and_lists_the_choices() {
    if engine().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = sample();
    ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "By branch", "rows": ["Branch"]}),
    );
    for (req, why) in [
        (
            json!({"rows": ["Region"]}),
            "No column called Region. Columns here: Branch, Month, Amount.",
        ),
        (
            json!({"values": ["Total of Amount"]}),
            "Sum, Average, Count",
        ),
        (
            json!({"values": ["Average of Month"]}),
            "doesn't hold numbers",
        ),
        (json!({}), "at least one column"),
        (json!({"rows": ["Branch"], "columns": ["Branch"]}), "twice"),
        (
            json!({"rows": ["Branch"], "filters": [{"column": "Month", "keep": ["Mar"]}]}),
            "Values there: Feb, Jan.",
        ),
        (
            json!({"rows": ["Branch"], "filters": [{"column": "Month", "setting": "Period"}]}),
            "No setting called Period",
        ),
    ] {
        let mut req = req;
        req["cmd"] = json!("add_pivot");
        req["from"] = json!("Sales");
        let said = refused(&mut s, &req);
        assert!(said.contains(why), "{req}: {said}");
    }
    let said = refused(&mut s, &json!({"cmd": "change_pivot", "pivot": "By month"}));
    assert_eq!(
        said,
        "No pivot table called By month. Pivot tables here: By branch."
    );
    let said = refused(
        &mut s,
        &json!({"cmd": "change_pivot", "pivot": "By branch", "from": "By branch"}),
    );
    assert!(said.contains("can't read it"), "{said}");
}

#[test]
fn totals_and_number_formats_reach_the_calc_table() {
    if engine().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = sample();
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "Grid", "rows": ["Branch"],
            "columns": ["Month"], "values": ["Sum of Amount", "Count"], "totals": "grand",
            "total_column": true, "formats": ["sum of amount: #,##0.0"]}),
    );
    assert_eq!(
        r["total_columns"],
        json!(["Total · Sum of Amount", "Total · Count"]),
        "{r}"
    );
    let view = r["view"].clone();
    assert_eq!(
        rows(&mut s, &view),
        json!([
            [
                "Branch",
                "Jan · Sum of Amount",
                "Feb · Sum of Amount",
                "Total · Sum of Amount",
                "Jan · Count",
                "Feb · Count",
                "Total · Count"
            ],
            [
                ["Dhaka", "10", "20", "30", "1", "1", "2"],
                ["Sylhet", "5", null, "5", "1", "0", "1"],
                ["Total", "15", "20", "35", "2", "1", "3"]
            ]
        ])
    );
    let shown = |s: &mut App| {
        ok(
            s,
            &json!({"cmd": "data_send_to_calc", "pipeline": view, "table": "Grid"}),
        );
        let state = ok(s, &json!({"cmd": "outline", "table": "Grid"}));
        let sheet = state["tables"][0]["sheet"].clone();
        let r = ok(
            s,
            &json!({"cmd": "calc_cells", "sheet": sheet, "top": 2, "left": 4, "rows": 3, "cols": 4}),
        );
        json!([r["cells"][2][0]["text"], r["cells"][2][3]["text"]])
    };
    assert_eq!(shown(&mut s), json!(["35.0", "3"]));

    // A summary that stays keeps its format; a list of formats replaces them all.
    ok(
        &mut s,
        &json!({"cmd": "change_pivot", "pivot": "Grid", "values": ["Count", "Sum of Amount"]}),
    );
    let layout = |s: &mut App| {
        let data = data(s);
        let all = data["pipelines"].as_array().unwrap().clone();
        all.last().unwrap()["pivot"].clone()
    };
    assert_eq!(layout(&mut s)["values"][1]["format"], "#,##0.0");
    ok(
        &mut s,
        &json!({"cmd": "change_pivot", "pivot": "Grid", "formats": ["Count: number"]}),
    );
    let now = layout(&mut s);
    assert_eq!(
        json!([now["values"][0]["format"], now["values"][1]["format"]]),
        json!(["number", null])
    );
    // One step of undo.
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(layout(&mut s)["values"][1]["format"], "#,##0.0");

    for (more, why) in [
        (
            json!({"formats": ["Sum of Rate: number"]}),
            "No value called Sum of Rate. Values here: Count, Sum of Amount.",
        ),
        (
            json!({"formats": ["Count: pretty"]}),
            "pretty is no number format. Formats: general, number",
        ),
        (
            json!({"subtotals_on_top": true}),
            "no subtotals to put on top",
        ),
        (
            json!({"columns": [], "total_column": true}),
            "A Total column needs columns",
        ),
    ] {
        let mut req = json!({"cmd": "change_pivot", "pivot": "Grid"});
        let more = more.as_object().unwrap().clone();
        req.as_object_mut().unwrap().extend(more);
        let said = refused(&mut s, &req);
        assert!(said.contains(why), "{req}: {said}");
    }
}

#[test]
fn values_are_shown_as_differences_and_ranks() {
    if engine().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = sample();
    // Refused, and nothing changes.
    for (values, said) in [
        (
            json!(["Sum of Amount as share of nothing"]),
            "share of nothing is no way to show values. Ways: share of grand total",
        ),
        (
            json!([
                "Count of Branch as share of grand total",
                "Max of Branch as share of grand total"
            ]),
            "Max of Branch doesn't hold numbers, so it can't be shown as share of grand total.",
        ),
        (
            json!(["Sum of Amount as difference from Region = East"]),
            "No column called Region.",
        ),
        (
            json!(["Sum of Amount as difference from Month = Jan"]),
            "in neither rows nor columns",
        ),
        (
            json!(["Sum of Amount as running total in Month"]),
            "goes along Month, which is in neither rows nor columns",
        ),
        (
            json!(["Sum of Amount as running total"]),
            "name the field that it goes along",
        ),
        (
            json!(["Average of Amount as running total in Branch"]),
            "it doesn't add up. Use Sum or Count.",
        ),
        (
            json!(["Product of Branch"]),
            "Branch doesn't hold numbers. Use Count of Branch.",
        ),
    ] {
        let said_now = refused(
            &mut s,
            &json!({"cmd": "add_pivot", "from": "Sales", "rows": ["Branch"], "values": values}),
        );
        assert!(said_now.contains(said), "{said_now}");
    }
    let said = refused(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "rows": ["Branch"], "columns": ["Month"],
            "values": ["Sum of Amount as difference from Month = Mar"]}),
    );
    assert!(said.contains("No item of Month called Mar"), "{said}");
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "Moves", "rows": ["Branch"],
            "columns": ["Month"], "totals": "grand",
            "values": ["Sum of Amount as difference from month = jan", "Sum of Amount as rank"]}),
    );
    let view = r["view"].clone();
    assert_eq!(
        rows(&mut s, &view),
        json!([
            [
                "Branch",
                "Jan · Sum of Amount as difference from Month = Jan",
                "Feb · Sum of Amount as difference from Month = Jan",
                "Jan · Sum of Amount as rank",
                "Feb · Sum of Amount as rank"
            ],
            [
                ["Dhaka", null, "10", "1", "1"],
                ["Sylhet", null, null, "2", null],
                ["Total", null, "5", null, null]
            ]
        ])
    );
    // Told in words before it runs, and taken back in one step.
    let ask = json!({"cmd": "change_pivot", "pivot": "Moves",
        "values": ["Sum of Amount as share of row total"]});
    let (told, _) = s.dry_run(serde_json::from_value(ask.clone()).unwrap());
    let told = serde_json::to_value(told).unwrap();
    assert!(
        told.to_string()
            .contains("show Sum of Amount as share of row total"),
        "{told}"
    );
    let before = data(&mut s);
    ok(&mut s, &ask);
    assert_ne!(data(&mut s), before);
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(data(&mut s), before);
}

#[test]
fn running_totals_and_the_new_summaries_are_made_and_undone() {
    if engine().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = sample();
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "Spread", "rows": ["Branch"],
            "totals": "grand", "values": ["Sum of Amount as running total in Branch",
                "first of Month", "Last of Amount", "Product of Amount", "Variance of Amount",
                "Standard deviation of Amount"]}),
    );
    let view = r["view"].clone();
    let shown = rows(&mut s, &view);
    assert_eq!(
        shown[0],
        json!([
            "Branch",
            "Sum of Amount as running total in Branch",
            "First of Month",
            "Last of Amount",
            "Product of Amount",
            "Variance of Amount",
            "Standard deviation of Amount"
        ])
    );
    assert_eq!(
        shown[1][0].as_array().unwrap()[..6],
        json!(["Dhaka", "30", "Jan", "20", "200", "50"])
            .as_array()
            .unwrap()[..]
    );
    assert_eq!(
        shown[1][1],
        json!(["Sylhet", "35", "Jan", "5", "5", null, null])
    );
    assert_eq!(shown[1][2][1], json!(null));
    assert_eq!(shown[1][2][3], json!("5"));
    let ask = json!({"cmd": "change_pivot", "pivot": "Spread", "columns": ["Month"],
        "values": ["Sum of Amount as running total in month"]});
    let (told, _) = s.dry_run(serde_json::from_value(ask.clone()).unwrap());
    let told = serde_json::to_value(told).unwrap().to_string();
    assert!(
        told.contains("show Sum of Amount as running total in Month"),
        "{told}"
    );
    let before = data(&mut s);
    ok(&mut s, &ask);
    // Along the columns, in their order.
    assert_eq!(
        rows(&mut s, &view),
        json!([
            ["Branch", "Jan", "Feb"],
            [
                ["Dhaka", "10", "30"],
                ["Sylhet", "5", "5"],
                ["Total", "15", "35"]
            ]
        ])
    );
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(data(&mut s), before);
}

#[test]
fn months_numbers_and_branches_are_put_in_order_and_some_are_kept() {
    if engine().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = sample();
    // Names of months go by the calendar, in rows too, and so does a
    // running total.
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "Months", "rows": ["Month"],
            "values": ["Sum of Amount as running total in Month"], "totals": "grand"}),
    );
    assert_eq!(
        rows(&mut s, &r["view"])[1],
        json!([["Jan", "15"], ["Feb", "35"], ["Total", null]])
    );
    // Numbers in ranges; 5 comes before 10.
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "Sizes", "rows": ["amount by 5"],
            "values": ["Count"], "totals": "grand"}),
    );
    assert_eq!(r["columns"], json!(["Amount by 5", "Count"]), "{r}");
    assert_eq!(
        rows(&mut s, &r["view"])[1],
        json!([
            ["5 to 10", "1"],
            ["10 to 15", "1"],
            ["20 to 25", "1"],
            ["Total", "3"]
        ])
    );
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "Plain", "rows": ["Amount"],
            "values": ["Count"], "totals": "grand"}),
    );
    assert_eq!(
        rows(&mut s, &r["view"])[1],
        json!([["5", "1"], ["10", "1"], ["20", "1"], ["Total", "3"]])
    );
    // The largest branch only; the total still counts the other.
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sales", "name": "Best", "rows": ["Branch"],
            "values": ["Sum of Amount"], "totals": "grand", "sort": ["Branch by Sum of Amount"],
            "conditions": ["Branch top 1 by Sum of Amount"]}),
    );
    let view = r["view"].clone();
    assert!(
        r["notes"].to_string().contains("still count everything"),
        "{r}"
    );
    assert_eq!(
        rows(&mut s, &view)[1],
        json!([["Dhaka", "30"], ["Total", "35"]])
    );
    // Told before it runs, taken back in one step.
    let ask = json!({"cmd": "change_pivot", "pivot": "Best", "sort": ["Branch descending"],
        "conditions": ["Month = Jan", "Branch where Sum of Amount > 4"]});
    let (told, _) = s.dry_run(serde_json::from_value(ask.clone()).unwrap());
    let told = serde_json::to_value(told).unwrap().to_string();
    for words in [
        "in order: Branch descending",
        "keep only: Month = Jan",
        "no longer keep only",
    ] {
        assert!(told.contains(words), "{words}: {told}");
    }
    let before = data(&mut s);
    ok(&mut s, &ask);
    assert_eq!(
        rows(&mut s, &view)[1],
        json!([["Sylhet", "5"], ["Dhaka", "10"], ["Total", "15"]])
    );
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(data(&mut s), before);
    // Other rows: what named a branch goes, with a note.
    let r = ok(
        &mut s,
        &json!({"cmd": "change_pivot", "pivot": "Best", "rows": ["Month"]}),
    );
    assert!(r["notes"].to_string().contains("No longer used"), "{r}");
    for (more, why) in [
        (
            json!({"rows": ["Month by year"]}),
            "Month holds text, not dates such as 2026-01-31",
        ),
        (
            json!({"sort": ["Branch by Sum of Amount"]}),
            "Fields here: Month.",
        ),
        (
            json!({"conditions": ["Month top 2 by Count"]}),
            "No value called Count.",
        ),
    ] {
        let mut req = json!({"cmd": "change_pivot", "pivot": "Best"});
        req.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let said = refused(&mut s, &req);
        assert!(said.contains(why), "{req}: {said}");
    }
}

#[test]
fn a_calculated_field_is_worked_out_from_the_sums() {
    if engine().is_none() {
        eprintln!("data worker not built; skipping");
        return;
    }
    let mut s = sample();
    let html = "<table><tr><th>Branch<th>Month<th>Net sales<th>Cost\
        <tr><td>Dhaka<td>Jan<td>100<td>50<tr><td>Dhaka<td>Feb<td>300<td>90\
        <tr><td>Sylhet<td>Jan<td>400<td>300</table>";
    let r = ok(&mut s, &json!({"cmd": "paste", "html": html}));
    let name = &r["blocks"][0]["content"]["table"];
    ok(
        &mut s,
        &json!({"cmd": "calc_rename_table", "table": name, "name": "Sold"}),
    );
    let fields = json!(["Margin = Profit / Net sales", "Profit = Net Sales - Cost"]);
    let r = ok(
        &mut s,
        &json!({"cmd": "add_pivot", "from": "Sold", "name": "Gain", "rows": ["Branch"],
            "values": ["Profit", "Margin", "Profit as share of grand total"],
            "calculated_fields": fields, "totals": "grand", "sort": ["Branch by Margin"]}),
    );
    let view = r["view"].clone();
    assert_eq!(
        rows(&mut s, &view),
        json!([
            [
                "Branch",
                "Profit",
                "Margin",
                "Profit as share of grand total"
            ],
            [
                ["Dhaka", "260", "0.65", "0.7222222222222222"],
                ["Sylhet", "100", "0.25", "0.2777777777777778"],
                ["Total", "360", "0.45", "1"]
            ]
        ])
    );
    let ask = json!({"cmd": "change_pivot", "pivot": "Gain", "columns": ["Month"],
        "values": ["Margin"], "total_column": true,
        "calculated_fields": ["Margin = ROUND((Net sales - Cost) / Net sales * 100, 0)"]});
    let (told, _) = s.dry_run(serde_json::from_value(ask.clone()).unwrap());
    let told = serde_json::to_value(told).unwrap().to_string();
    for words in [
        "calculated field: Margin = ROUND(",
        "no more calculated field: Profit = Net Sales - Cost",
    ] {
        assert!(told.contains(words), "{words}: {told}");
    }
    let before = data(&mut s);
    ok(&mut s, &ask);
    assert_eq!(
        rows(&mut s, &view)[1],
        json!([
            ["Dhaka", "50", "70", "65"],
            ["Sylhet", "25", null, "25"],
            ["Total", "30", "70", "45"]
        ])
    );
    ok(&mut s, &json!({"cmd": "undo"}));
    assert_eq!(data(&mut s), before);
    for (more, why) in [
        (
            json!({"calculated_fields": ["Profit = Net sales - Costs"]}),
            "no column called Costs. Columns with numbers: Net sales, Cost.",
        ),
        (
            json!({"calculated_fields": []}),
            "Profit is in values, so its formula can't be taken out.",
        ),
        (
            json!({"rows": ["Profit"]}),
            "Profit is a calculated field, which goes in values only.",
        ),
        (
            json!({"values": ["Average of Profit"]}),
            "Profit is worked out from sums, so it has no other summary. Write Profit.",
        ),
        (
            json!({"values": ["Margin as running total in Branch"]}),
            "Margin can't be shown as a running total",
        ),
    ] {
        let mut req = json!({"cmd": "change_pivot", "pivot": "Gain"});
        req.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let said = refused(&mut s, &req);
        assert!(said.contains(why), "{req}: {said}");
    }
}
