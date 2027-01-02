use docugrid_charts::{
    Axis, ChartError, ChartKind, ChartSet, ChartSpec, MAX_DATA_POINTS, Series, Sparkline,
    SparklineKind, render,
};

fn series(name: &str, values: &[f64]) -> Series {
    Series {
        name: name.into(),
        values: values.iter().copied().map(Some).collect(),
        axis: Axis::Left,
    }
}

fn spec(kind: ChartKind) -> ChartSpec {
    ChartSpec {
        kind,
        name: None,
        title: Some("Deposits by quarter".into()),
        categories: vec!["Q1".into(), "Q2".into(), "Q3".into(), "Q4".into()],
        x_values: None,
        series: vec![series("Term", &[120.0, 132.0, 101.0, 134.0])],
        totals: vec![],
        data_labels: true,
        palette: vec!["#1F4E79".into(), "#C55A11".into()],
        width_px: 800,
        height_px: 450,
    }
}

fn assert_clean(svg: &str) {
    assert!(svg.starts_with("<svg"), "{svg:.80}");
    for bad in ["<script", "<image", "onload=", "foreignObject"] {
        assert!(!svg.contains(bad), "{bad} in chart SVG");
    }
}

#[test]
fn every_chart_kind_renders_clean_svg() {
    for kind in [
        ChartKind::Bar,
        ChartKind::HorizontalBar,
        ChartKind::StackedBar,
        ChartKind::Line,
        ChartKind::Waterfall,
        ChartKind::Pie,
        ChartKind::Donut,
    ] {
        let mut s = spec(kind);
        if kind == ChartKind::StackedBar {
            s.series.push(series("Demand", &[80.0, 70.0, 90.0, 60.0]));
        }
        if kind == ChartKind::Waterfall {
            s.totals = vec![3];
        }
        let out = render(&s).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        assert_clean(&out.svg);
        assert!(
            !out.svg
                .replace("http://www.w3.org/2000/svg", "")
                .contains("http"),
            "{kind:?} refers outside itself"
        );
        assert!(out.svg.contains("Q2"), "{kind:?} lost its labels");
    }

    let mut combo = spec(ChartKind::DualAxisCombo);
    let mut rate = series("Rate %", &[7.5, 7.9, 8.2, 8.1]);
    rate.axis = Axis::Right;
    combo.series.push(rate);
    assert_clean(&render(&combo).expect("combo").svg);

    let mut heat = spec(ChartKind::Heatmap);
    heat.series.push(series("Demand", &[1.0, 2.0, 3.0, 4.0]));
    assert_clean(&render(&heat).expect("heatmap").svg);

    let mut scatter = spec(ChartKind::Scatter);
    scatter.categories.clear();
    scatter.x_values = Some(vec![1.0, 2.0, 3.0, 4.0]);
    assert_clean(&render(&scatter).expect("scatter").svg);
}

#[test]
fn bangla_and_arabic_labels_survive() {
    let mut s = spec(ChartKind::Bar);
    s.categories = vec![
        "ঢাকা".into(),
        "الرياض".into(),
        "Dhaka".into(),
        "চট্টগ্রাম".into(),
    ];
    let out = render(&s).expect("renders");
    assert!(out.svg.contains("ঢাকা") && out.svg.contains("الرياض"));
}

#[test]
fn the_5000_point_cap_holds() {
    let mut s = spec(ChartKind::Line);
    s.categories = (0..2_501).map(|i| i.to_string()).collect();
    s.series = vec![series("A", &[1.0; 2_501]), series("B", &[2.0; 2_501])];
    match render(&s) {
        Err(ChartError::TooManyPoints { points, limit }) => {
            assert_eq!(points, 5_002);
            assert_eq!(limit, MAX_DATA_POINTS);
        }
        other => panic!("expected the cap, got {other:?}"),
    }
    s.categories.truncate(2_500);
    for se in &mut s.series {
        se.values.truncate(2_500);
    }
    assert_eq!(render(&s).expect("5,000 points render").points, 5_000);
}

#[test]
fn bad_specs_are_refused() {
    let mut s = spec(ChartKind::Bar);
    s.palette = vec!["red".into()];
    assert!(matches!(render(&s), Err(ChartError::Invalid(_))));

    let mut s = spec(ChartKind::Bar);
    s.series[0].values[1] = Some(f64::NAN);
    assert!(matches!(render(&s), Err(ChartError::Invalid(_))));

    let mut s = spec(ChartKind::Bar);
    s.series[0].values.pop();
    assert!(matches!(render(&s), Err(ChartError::Invalid(_))));

    let mut s = spec(ChartKind::Bar);
    s.width_px = 100_000;
    assert!(matches!(render(&s), Err(ChartError::Invalid(_))));

    let mut s = spec(ChartKind::Pie);
    s.series[0].values[0] = Some(-1.0);
    assert!(matches!(render(&s), Err(ChartError::Invalid(_))));

    let mut s = spec(ChartKind::DualAxisCombo);
    s.series.push(series("also left", &[1.0, 2.0, 3.0, 4.0]));
    assert!(matches!(render(&s), Err(ChartError::Invalid(_))));
}

#[test]
fn markup_in_labels_stays_text() {
    let mut s = spec(ChartKind::Bar);
    s.title = Some(r#"</text><script>alert(1)</script><image href="https://x"/>"#.into());
    let out = render(&s).expect("renders");
    assert_clean(&out.svg);
    assert!(
        out.svg.contains("&lt;script&gt;"),
        "title kept as escaped text"
    );
}

#[test]
fn charts_json_rejects_raw_svg_and_unknown_fields() {
    let ok = br##"{"charts":{"c1":{"kind":"bar","categories":["A"],"series":[{"name":"S","values":[1]}]}}}"##;
    assert_eq!(ChartSet::from_json(ok).expect("valid").charts.len(), 1);
    let svg = br#"{"charts":{"c1":{"kind":"bar","svg":"<svg onload=alert(1)>","categories":["A"],"series":[{"name":"S","values":[1]}]}}}"#;
    assert!(ChartSet::from_json(svg).is_err());
    let bad_id = br#"{"charts":{"../x":{"kind":"bar","categories":["A"],"series":[{"name":"S","values":[1]}]}}}"#;
    assert!(ChartSet::from_json(bad_id).is_err());
}

#[test]
fn chart_bindings_read_one_table_or_one_view() {
    let set = |binding: &str| {
        format!(
            r#"{{"charts":{{"c1":{{"kind":"bar","name":"Sales","categories":["A"],"series":[{{"name":"S","values":[1]}}]}}}},"bindings":{{"c1":{binding}}}}}"#
        )
    };
    let table = set(r#"{"table":"Sales","series_columns":["S"]}"#);
    assert!(ChartSet::from_json(table.as_bytes()).is_ok());
    let view = set(r#"{"view":"view3","series_columns":["S"]}"#);
    let parsed = ChartSet::from_json(view.as_bytes()).expect("a view binding is valid");
    assert_eq!(parsed.charts["c1"].name.as_deref(), Some("Sales"));
    for bad in [
        r#"{"series_columns":["S"]}"#,
        r#"{"table":"Sales","view":"view3","series_columns":["S"]}"#,
        r#"{"view":"../x","series_columns":["S"]}"#,
        r#"{"view":"","series_columns":["S"]}"#,
    ] {
        assert!(ChartSet::from_json(set(bad).as_bytes()).is_err(), "{bad}");
    }
    let long = format!(
        r#"{{"charts":{{"c1":{{"kind":"bar","name":"{}","categories":["A"],"series":[{{"name":"S","values":[1]}}]}}}}}}"#,
        "x".repeat(10_000)
    );
    assert!(
        ChartSet::from_json(long.as_bytes()).is_err(),
        "names are labels"
    );
}

#[test]
fn sparklines_render() {
    for kind in [SparklineKind::Line, SparklineKind::MiniBar] {
        let s = Sparkline {
            kind,
            values: vec![3.0, -1.0, 4.0, 1.5, 9.0],
            color: "#1F4E79".into(),
        };
        let svg = s.svg().expect("renders");
        assert_clean(&svg);
    }
    let bad = Sparkline {
        kind: SparklineKind::Line,
        values: vec![],
        color: "#1F4E79".into(),
    };
    assert!(bad.svg().is_err());
}

#[test]
fn data_labels_round_a_half_up_as_excel_does() {
    for kind in [
        ChartKind::Bar,
        ChartKind::HorizontalBar,
        ChartKind::Line,
        ChartKind::Waterfall,
    ] {
        let mut s = spec(kind);
        s.series = vec![series("Term", &[105.25, 20.35, 88.65, 60.5])];
        let out = render(&s).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        for label in [">105.3<", ">20.4<", ">88.7<", ">60.5<"] {
            assert!(out.svg.contains(label), "{kind:?} has no {label}");
        }
    }
    let mut s = spec(ChartKind::Bar);
    s.series = vec![series("Term", &[0.125, -105.255, 0.5, 1.005])];
    let out = render(&s).unwrap_or_else(|e| panic!("{e}"));
    for label in [">0.13<", ">-105.26<", ">0.5<", ">1.01<"] {
        assert!(out.svg.contains(label), "no {label}");
    }
}
