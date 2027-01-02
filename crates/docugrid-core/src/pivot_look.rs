//! How a pivot table stands in a report: the three layout forms, labels said
//! once, blank lines and closed groups.
//!
//! The Calc table made from a pivot table keeps every row with all its labels,
//! so charts, formulas and pivot tables that read it never see a blank line
//! or a closed group. Only the report's table is laid out: the page, the PDF
//! and the Word copy, which all read [`crate::ResolvedData`].
//!
//! Which rows are totals is read from where they stand, not from the word in
//! them (a branch can be called Total): the builder's step puts the grand
//! total last, and each group's subtotal last or first in its group. A table
//! that doesn't fit the pivot table, because it was changed by hand or not
//! refreshed yet, is shown as it is.

use docugrid_calc::{CalcWorkbook, TableGeometry};
use docugrid_pipeline::{DataQueries, GroupTotals, Id, PivotForm, PivotLayout};
use docugrid_typeset::{CellPlace, CellStyle, ColumnAlign, Merges, TableColumn, TableData};

use crate::pivot::as_shown;

/// What a total row's label says.
const TOTAL: &str = "Total";
/// Between a group's name and those of the groups it is in.
pub(crate) const INSIDE: &str = " > ";

/// The pivot table that fills a Calc table: its view and layout.
pub(crate) fn pivot_of<'a>(
    queries: &'a DataQueries,
    t: &TableGeometry,
) -> Option<(&'a Id, PivotLayout)> {
    let view = Id::new(t.source.as_deref()?).ok()?;
    let p = queries.pipeline(&view)?;
    Some((&p.id, as_shown(p.pivot.as_ref()?, &p.steps)))
}

/// Whether the report shows the pivot table in another way than Calc does.
fn has_look(l: &PivotLayout) -> bool {
    l.form != PivotForm::Tabular || l.labels_once || l.blank_lines || !l.closed.is_empty()
}

/// A part of a pivot table.
#[derive(Debug)]
enum Node {
    Row(usize),
    Group(Group),
}

#[derive(Debug)]
struct Group {
    label: String,
    /// Its first row, where its label stands.
    first: usize,
    /// Its subtotal.
    total: Option<usize>,
    inside: Vec<Node>,
}

/// A pivot table's rows, as groups.
#[derive(Debug)]
struct Tree {
    nodes: Vec<Node>,
    grand: Option<usize>,
}

/// Reads the groups from the labels of each row. `None` when the rows are
/// not as the builder's step gives them.
fn read_tree(layout: &PivotLayout, labels: &[Vec<String>]) -> Option<Tree> {
    let mut rows = 0..labels.len();
    let mut grand = None;
    if layout.totals != GroupTotals::None && !rows.is_empty() {
        let last = rows.next_back()?;
        if !labels[last].iter().all(|l| l == TOTAL) {
            return None;
        }
        grand = Some(last);
    }
    let subtotals = (layout.totals == GroupTotals::Subtotals).then_some(layout.subtotals_on_top);
    Some(Tree {
        nodes: read_nodes(labels, rows, (0, layout.rows.len()), subtotals)?,
        grand,
    })
}

/// The groups of `rows` by the label at `depth` of `deep`. `subtotals` says
/// whether they stand on top, if there are any.
fn read_nodes(
    labels: &[Vec<String>],
    rows: std::ops::Range<usize>,
    (depth, deep): (usize, usize),
    subtotals: Option<bool>,
) -> Option<Vec<Node>> {
    if depth + 1 >= deep {
        return Some(rows.map(Node::Row).collect());
    }
    let mut out = Vec::new();
    let mut from = rows.start;
    while from < rows.end {
        let label = &labels[from][depth];
        let size = labels[from..rows.end]
            .iter()
            .take_while(|l| l[depth] == *label)
            .count();
        let mut inside = from..from + size;
        let total = match subtotals {
            None => None,
            Some(on_top) => {
                let at = if on_top {
                    inside.next()
                } else {
                    inside.next_back()
                }?;
                if inside.is_empty() || !labels[at][depth + 1..].iter().all(|l| l == TOTAL) {
                    return None;
                }
                Some(at)
            }
        };
        out.push(Node::Group(Group {
            label: label.clone(),
            first: inside.start,
            total,
            inside: read_nodes(labels, inside, (depth + 1, deep), subtotals)?,
        }));
        from += size;
    }
    Some(out)
}

/// A group's name as people and commands write it: `East`, or
/// `East > Gulshan` for one in a group.
pub(crate) fn group_name(path: &[String]) -> String {
    path.join(INSIDE)
}

/// A group's path, and its first and last row.
type GroupRows = (Vec<String>, std::ops::RangeInclusive<usize>);

/// The groups of the pivot table in Calc table `t`, in order, each with its
/// path and the rows (0 the first under the names) that it holds.
pub(crate) fn groups_in(
    calc: &CalcWorkbook,
    t: &TableGeometry,
    layout: &PivotLayout,
) -> Option<Vec<GroupRows>> {
    fn walk(nodes: &[Node], path: &mut Vec<String>, out: &mut Vec<GroupRows>) -> usize {
        let mut last = 0;
        for n in nodes {
            last = match n {
                Node::Row(r) => *r,
                Node::Group(g) => {
                    path.push(g.label.clone());
                    let at = out.len();
                    out.push((path.clone(), 0..=0));
                    let end = walk(&g.inside, path, out);
                    path.pop();
                    let total = g.total.unwrap_or(end);
                    out[at].1 = g.first.min(total)..=end.max(total);
                    end.max(total)
                }
            };
        }
        last
    }
    let labels = labels_of(calc, t, layout)?;
    let tree = read_tree(layout, &labels)?;
    let mut out = Vec::new();
    walk(&tree.nodes, &mut Vec::new(), &mut out);
    Some(out)
}

/// What names each row of a pivot table whose labels are `labels`: all of its
/// labels for a row of data, those of its group for a subtotal, and none for
/// the grand total. `None` when the rows are not as the builder's step gives
/// them.
pub(crate) fn row_names(layout: &PivotLayout, labels: &[Vec<String>]) -> Option<Vec<Vec<String>>> {
    fn walk(nodes: &[Node], depth: usize, out: &mut [Vec<String>]) {
        for n in nodes {
            let Node::Group(g) = n else { continue };
            if let Some(total) = g.total {
                out[total].truncate(depth);
            }
            walk(&g.inside, depth + 1, out);
        }
    }
    let mut out = labels.to_vec();
    if layout.rows.is_empty() {
        return Some(out);
    }
    let tree = read_tree(layout, labels)?;
    walk(&tree.nodes, 1, &mut out);
    if let Some(grand) = tree.grand {
        out[grand].clear();
    }
    Some(out)
}

/// The same for each row of the pivot table in Calc table `t`.
pub(crate) fn row_names_in(
    calc: &CalcWorkbook,
    t: &TableGeometry,
    layout: &PivotLayout,
) -> Option<Vec<Vec<String>>> {
    if layout.rows.is_empty() {
        return Some((0..t.rows).map(|_| Vec::new()).collect());
    }
    row_names(layout, &labels_of(calc, t, layout)?)
}

/// Whether the first columns of `t` are the pivot table's row labels.
fn fits(t: &TableGeometry, layout: &PivotLayout) -> bool {
    !layout.rows.is_empty()
        && layout.rows.len() <= t.columns.len()
        && layout
            .rows
            .iter()
            .zip(&t.columns)
            .all(|(a, b)| a.as_str() == b)
}

fn labels_of(
    calc: &CalcWorkbook,
    t: &TableGeometry,
    layout: &PivotLayout,
) -> Option<Vec<Vec<String>>> {
    if !fits(t, layout) {
        return None;
    }
    let columns = i32::try_from(layout.rows.len()).ok()?;
    let row = |r: i32| {
        (0..columns)
            .map(|c| {
                let cell = calc.formatted(&t.sheet, t.header_row + 1 + r, t.left_col + c);
                cell.unwrap_or_default()
            })
            .collect()
    };
    Some((0..t.rows).map(row).collect())
}

/// A row of the laid out table.
#[derive(Debug, Default)]
struct Line {
    /// The text of each label column; in the compact form, of the one.
    labels: Vec<String>,
    /// The row whose figures it shows.
    values: Option<usize>,
    /// The row that its labels are from.
    label_row: Option<usize>,
    /// How many groups it is in, in the compact form.
    indent: u8,
    /// The name or the total of a group, in the outline and compact forms.
    bold: bool,
}

struct Writer<'a> {
    layout: &'a PivotLayout,
    rows: &'a [Vec<String>],
    out: Vec<Line>,
    /// A blank line is due before the next row.
    blank: bool,
    /// The labels of the groups that the next row is in, each with whether
    /// a row has said it already.
    open: Vec<(String, bool)>,
}

impl Writer<'_> {
    fn compact(&self) -> bool {
        self.layout.form == PivotForm::Compact
    }

    fn push(&mut self, line: Line) {
        if std::mem::take(&mut self.blank) && !self.out.is_empty() {
            self.out.push(Line {
                labels: vec![String::new(); line.labels.len()],
                ..Line::default()
            });
        }
        self.out.push(line);
    }

    /// The labels of the groups outside, then `own`, then empty ones.
    fn labels(&mut self, own: &[&str]) -> Vec<String> {
        if self.compact() {
            return vec![own.first().copied().unwrap_or("").to_owned()];
        }
        let once = self.layout.labels_once;
        let outer = self.open.iter_mut().map(|(label, said)| {
            if std::mem::replace(said, true) && once {
                String::new()
            } else {
                label.clone()
            }
        });
        let mut all: Vec<String> = outer.collect();
        all.extend(own.iter().map(|&o| o.to_owned()));
        all.resize(self.layout.rows.len(), String::new());
        all
    }

    /// The label of a total in the tabular form, in each column it sums up
    /// unless labels are said once.
    fn totals(&self, before: usize) -> Vec<&'static str> {
        let columns = self.layout.rows.len() - before;
        vec![
            TOTAL;
            if self.layout.labels_once {
                columns.min(1)
            } else {
                columns
            }
        ]
    }

    fn nodes(&mut self, nodes: &[Node]) {
        for n in nodes {
            match n {
                Node::Row(r) => {
                    let own = self.rows[*r].last().cloned().unwrap_or_default();
                    let indent = self.indent(0);
                    let labels = self.labels(&[&own]);
                    self.push(Line {
                        labels,
                        values: Some(*r),
                        label_row: Some(*r),
                        indent,
                        bold: false,
                    });
                }
                Node::Group(g) => {
                    self.group(g);
                    self.blank = self.layout.blank_lines;
                }
            }
        }
    }

    fn indent(&self, less: usize) -> u8 {
        if self.compact() {
            u8::try_from(self.open.len() - less).unwrap_or(u8::MAX)
        } else {
            0
        }
    }

    fn group(&mut self, g: &Group) {
        let mut path: Vec<String> = self.open.iter().map(|(l, _)| l.clone()).collect();
        path.push(g.label.clone());
        let closed = g.total.is_some() && self.layout.closed.contains(&path);
        let on_top = self.layout.subtotals_on_top;
        if self.layout.form == PivotForm::Tabular {
            self.open.push((g.label.clone(), false));
            if closed || on_top {
                self.tabular_total(g);
            }
            if !closed {
                self.nodes(&g.inside);
                self.blank = false;
                if !on_top {
                    self.tabular_total(g);
                }
            }
            self.open.pop();
            return;
        }
        // The group's name has a row of its own, with the subtotal when that
        // is on top or all there is to see.
        let indent = self.indent(0);
        let labels = self.labels(&[&g.label]);
        self.push(Line {
            labels,
            values: g.total.filter(|_| closed || on_top),
            label_row: Some(g.first),
            indent,
            bold: true,
        });
        if closed {
            return;
        }
        self.open.push((g.label.clone(), true));
        self.nodes(&g.inside);
        self.open.pop();
        if let Some(total) = g.total.filter(|_| !on_top) {
            self.blank = false;
            let labels = self.labels(&[&format!("{} {TOTAL}", g.label)]);
            self.push(Line {
                labels,
                values: Some(total),
                label_row: Some(total),
                indent,
                bold: true,
            });
        }
    }

    fn tabular_total(&mut self, g: &Group) {
        if let Some(total) = g.total {
            let own = self.totals(self.open.len());
            let labels = self.labels(&own);
            self.push(Line {
                labels,
                values: Some(total),
                label_row: Some(total),
                ..Line::default()
            });
        }
    }
}

/// The report's table of Calc table `t`, whose cells `data` has as they are
/// in Calc, in the look of the pivot table that fills it.
pub(crate) fn lay_out(t: &TableGeometry, layout: &PivotLayout, data: TableData) -> TableData {
    let deep = layout.rows.len();
    if !has_look(layout) || !fits(t, layout) {
        return data;
    }
    let labels: Vec<Vec<String>> = data.rows.iter().map(|r| r[..deep].to_vec()).collect();
    let Some(tree) = read_tree(layout, &labels) else {
        return data;
    };
    let mut w = Writer {
        layout,
        rows: &labels,
        out: Vec::new(),
        blank: false,
        open: Vec::new(),
    };
    w.nodes(&tree.nodes);
    if let Some(grand) = tree.grand {
        let tabular = layout.form == PivotForm::Tabular;
        let own = if tabular { w.totals(0) } else { vec![TOTAL] };
        let labels = w.labels(&own);
        w.push(Line {
            labels,
            values: Some(grand),
            label_row: Some(grand),
            indent: 0,
            bold: !tabular,
        });
    }
    let lines = w.out;
    drop_in(&data, &lines, deep, layout)
}

/// `data` with its rows as `lines` say, and `deep` label columns.
fn drop_in(data: &TableData, lines: &[Line], deep: usize, layout: &PivotLayout) -> TableData {
    let compact = layout.form == PivotForm::Compact;
    let look = |row: Option<usize>, col: usize| -> CellStyle {
        row.and_then(|r| data.styles.get(r)?.get(col))
            .cloned()
            .unwrap_or_default()
    };
    let mut rows = Vec::with_capacity(lines.len());
    let mut styles = Vec::with_capacity(lines.len());
    let mut places = Vec::with_capacity(lines.len());
    for line in lines {
        let mut texts = line.labels.clone();
        // The Calc cell of a label: in the compact form, that of its group.
        let from = |c: usize| {
            if compact {
                usize::from(line.indent).min(deep - 1)
            } else {
                c
            }
        };
        let mut looks: Vec<CellStyle> = (0..texts.len())
            .map(|c| CellStyle {
                indent: line.indent,
                ..look(line.label_row, from(c))
            })
            .collect();
        let mut place: Vec<CellPlace> = (0..texts.len())
            .map(|c| line.label_row.map(|r| (r + 1, from(c))))
            .collect();
        for c in deep..data.columns.len() {
            let text = line.values.and_then(|r| data.rows[r].get(c));
            texts.push(text.cloned().unwrap_or_default());
            looks.push(look(line.values, c));
            place.push(line.values.map(|r| (r + 1, c)));
        }
        for l in &mut looks {
            l.bold |= line.bold;
        }
        rows.push(texts);
        styles.push(looks);
        places.push(place);
    }
    if styles.iter().flatten().all(CellStyle::is_plain) {
        styles.clear();
    }
    let mut out = TableData {
        rows,
        styles,
        // A merged cell would be over other rows now.
        merges: Merges::default(),
        places: Some(places),
        ..data.clone()
    };
    if compact {
        let names: Vec<&str> = out.columns[..deep]
            .iter()
            .map(|c| c.header.as_str())
            .collect();
        let first = TableColumn {
            header: names.join(" / "),
            align: ColumnAlign::Start,
        };
        out.columns.splice(..deep, [first]);
        if !out.header_styles.is_empty() {
            out.header_styles.drain(1..deep);
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use docugrid_pipeline::ColumnName;

    fn table(rows: &[&str]) -> (TableGeometry, TableData) {
        let rows: Vec<Vec<String>> = rows
            .iter()
            .map(|r| r.split('|').map(str::to_owned).collect())
            .collect();
        let columns = ["Region", "Branch", "Sum"];
        let t = TableGeometry {
            name: "P".into(),
            sheet: "P".into(),
            header_row: 1,
            left_col: 1,
            columns: columns.map(str::to_owned).to_vec(),
            rows: i32::try_from(rows.len()).unwrap(),
            totals: false,
            source: Some("view_1".into()),
        };
        let data = TableData {
            columns: columns
                .map(|c| TableColumn {
                    header: c.to_owned(),
                    align: ColumnAlign::Start,
                })
                .to_vec(),
            rows,
            ..TableData::default()
        };
        (t, data)
    }

    fn layout(totals: GroupTotals) -> PivotLayout {
        PivotLayout {
            rows: ["Region", "Branch"]
                .map(|c| ColumnName::new(c).unwrap())
                .to_vec(),
            totals,
            ..PivotLayout::default()
        }
    }

    fn shown(rows: &[&str], l: &PivotLayout) -> Vec<String> {
        let (t, data) = table(rows);
        let data = lay_out(&t, l, data);
        let indent = |r: usize| data.styles.get(r).map_or(0, |s| usize::from(s[0].indent));
        let rows = data.rows.iter().enumerate();
        rows.map(|(r, cells)| format!("{}{}", ">".repeat(indent(r)), cells.join("|")))
            .collect()
    }

    /// A branch called Total, to be told from the totals.
    const BOTTOM: [&str; 6] = [
        "East|Banani|5",
        "East|Total|40",
        "East|Total|45",
        "West|Uttara|60",
        "West|Total|60",
        "Total|Total|105",
    ];

    #[test]
    fn the_three_forms_with_subtotals_below() {
        let rows = &BOTTOM;
        let mut l = layout(GroupTotals::Subtotals);
        assert_eq!(shown(rows, &l), rows, "as in Calc until it is asked for");
        l.labels_once = true;
        assert_eq!(
            shown(rows, &l),
            [
                "East|Banani|5",
                "|Total|40",
                "|Total|45",
                "West|Uttara|60",
                "|Total|60",
                "Total||105"
            ]
        );
        l.form = PivotForm::Outline;
        l.blank_lines = true;
        assert_eq!(
            shown(rows, &l),
            [
                "East||",
                "|Banani|5",
                "|Total|40",
                "East Total||45",
                "||",
                "West||",
                "|Uttara|60",
                "West Total||60",
                "||",
                "Total||105"
            ]
        );
        l.form = PivotForm::Compact;
        l.closed = vec![vec!["East".into()]];
        assert_eq!(
            shown(rows, &l),
            [
                "East|45",
                "|",
                "West|",
                ">Uttara|60",
                "West Total|60",
                "|",
                "Total|105"
            ]
        );
        l.form = PivotForm::Tabular;
        l.labels_once = false;
        assert_eq!(
            shown(rows, &l),
            [
                "East|Total|45",
                "||",
                "West|Uttara|60",
                "West|Total|60",
                "||",
                "Total|Total|105"
            ]
        );
    }

    #[test]
    fn subtotals_on_top_and_none() {
        let rows = &[
            "East|Total|45",
            "East|Banani|5",
            "East|Gulshan|40",
            "West|Total|60",
            "West|Uttara|60",
            "Total|Total|105",
        ];
        let mut l = layout(GroupTotals::Subtotals);
        l.subtotals_on_top = true;
        l.form = PivotForm::Compact;
        let compact = [
            "East|45",
            ">Banani|5",
            ">Gulshan|40",
            "West|60",
            ">Uttara|60",
            "Total|105",
        ];
        assert_eq!(shown(rows, &l), compact);
        l.form = PivotForm::Outline;
        l.closed = vec![vec!["West".into()]];
        assert_eq!(
            shown(rows, &l),
            [
                "East||45",
                "East|Banani|5",
                "East|Gulshan|40",
                "West||60",
                "Total||105"
            ]
        );
        // Without subtotals a group has none to show, so it stays open.
        let mut none = layout(GroupTotals::None);
        none.labels_once = true;
        none.blank_lines = true;
        none.closed = l.closed.clone();
        let plain = &["East|Banani|5", "East|Gulshan|40", "West|Uttara|60"];
        assert_eq!(
            shown(plain, &none),
            ["East|Banani|5", "|Gulshan|40", "||", "West|Uttara|60"]
        );
    }

    #[test]
    fn cells_keep_their_place_in_calc() {
        let (t, mut data) = table(&BOTTOM);
        data.styles = vec![vec![CellStyle::default(); 3]; 6];
        data.styles[3][2].italic = true;
        let mut l = layout(GroupTotals::Subtotals);
        l.form = PivotForm::Compact;
        l.blank_lines = true;
        let out = lay_out(&t, &l, data);
        assert_eq!(out.columns.len(), 2);
        assert_eq!(out.columns[0].header, "Region / Branch");
        let uttara = out.rows.iter().position(|r| r[0] == "Uttara").unwrap();
        let places = out.places.as_ref().unwrap();
        assert_eq!(places[uttara], [Some((4, 1)), Some((4, 2))]);
        assert!(out.styles[uttara][1].italic);
        assert_eq!(places[uttara - 1][1], None, "a group's name has no figure");
        assert_eq!(places[uttara - 2], [None, None], "a blank line");
    }

    #[test]
    fn a_table_that_does_not_fit_stays_as_it_is() {
        let mut l = layout(GroupTotals::Subtotals);
        l.form = PivotForm::Compact;
        for rows in [
            // The subtotal of West is gone; the last row is no total.
            &[
                "East|Banani|5",
                "East|Total|5",
                "West|Uttara|6",
                "Total|Total|11",
            ][..],
            &["East|Banani|5", "East|Total|5"][..],
        ] {
            assert_eq!(shown(rows, &l), rows);
        }
        assert!(shown(&[], &l).is_empty());
        let (mut t, data) = table(&BOTTOM);
        t.columns[1] = "Office".into();
        assert_eq!(lay_out(&t, &l, data.clone()), data);
    }

    #[test]
    fn groups_in_groups() {
        let columns = ["A", "B", "C", "N"];
        let rows = [
            "x|p|1|1",
            "x|p|Total|1",
            "x|q|1|2",
            "x|q|Total|2",
            "x|Total|Total|3",
            "Total|Total|Total|3",
        ];
        let (mut t, mut data) = table(&rows);
        t.columns = columns.map(str::to_owned).to_vec();
        data.columns = columns
            .map(|c| TableColumn {
                header: c.to_owned(),
                align: ColumnAlign::Start,
            })
            .to_vec();
        let mut l = PivotLayout {
            rows: ["A", "B", "C"]
                .map(|c| ColumnName::new(c).unwrap())
                .to_vec(),
            totals: GroupTotals::Subtotals,
            labels_once: true,
            blank_lines: true,
            closed: vec![vec!["x".into(), "q".into()]],
            ..PivotLayout::default()
        };
        let text = |l: &PivotLayout| -> Vec<String> {
            let out = lay_out(&t, l, data.clone());
            out.rows.iter().map(|r| r.join("|")).collect()
        };
        assert_eq!(
            text(&l),
            [
                "x|p|1|1",
                "||Total|1",
                "|||",
                "|q|Total|2",
                "|Total||3",
                "|||",
                "Total|||3"
            ]
        );
        l.form = PivotForm::Outline;
        l.blank_lines = false;
        assert_eq!(
            text(&l),
            [
                "x|||",
                "|p||",
                "||1|1",
                "|p Total||1",
                "|q||2",
                "x Total|||3",
                "Total|||3"
            ]
        );
    }
}
