//! Cell borders and vertical alignment (Phase WP, session 9): what a cell's
//! edges look like, which cells a border change writes to, and the names
//! that IronCalc and `.xlsx` files don't share.
//!
//! IronCalc 0.9.1 writes border styles in small letters that Excel doesn't
//! know (`mediumdashed`), reads back neither dashed nor dotted lines, and
//! has no "not set" for the vertical alignment, only its default, bottom.
//! So in memory a dotted line is `SlantDashDot`, a dashed one `MediumDashed`
//! and a chosen bottom `Justify`; `to_file` and `from_file` change the
//! names in `xl/styles.xml` on the way out and in.

use std::io::{Cursor, Read, Write};

use ironcalc_base::types::{Border, BorderItem, BorderStyle, Color, Style, VerticalAlignment};
use serde::{Deserialize, Serialize};

use crate::edit::{CellRange, colour_hex, is_hex_colour};
use crate::{CalcError, CalcWorkbook, Result, engine};

/// How a cell's border line is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum LineStyle {
    /// 0.75 pt.
    #[default]
    Thin,
    /// 1.5 pt.
    Medium,
    /// 2.25 pt.
    Thick,
    Dashed,
    Dotted,
    /// Two thin lines, as under a grand total.
    Double,
}

/// One edge of a cell.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CellEdge {
    #[serde(default)]
    pub style: LineStyle,
    /// `#RRGGBB`; left out, the text's colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// The edges of a cell that have a line.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CellBorders {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<CellEdge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bottom: Option<CellEdge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub left: Option<CellEdge>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub right: Option<CellEdge>,
}

impl CellBorders {
    /// Whether no edge has a line.
    #[must_use]
    pub fn is_none(&self) -> bool {
        *self == Self::default()
    }
}

/// The edges of a range that a border change is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum BorderEdges {
    /// Every edge of every cell.
    All,
    /// Round the range.
    Outside,
    /// Between its cells.
    Inside,
    Top,
    Bottom,
    Left,
    Right,
}

/// Lines for the edges of a range, or no lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct BorderChange {
    pub edges: BorderEdges,
    /// Left out: the lines go.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<CellEdge>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

impl Side {
    const ALL: [Self; 4] = [Self::Top, Self::Bottom, Self::Left, Self::Right];

    fn of(self, b: &mut Border) -> &mut Option<BorderItem> {
        match self {
            Self::Top => &mut b.top,
            Self::Bottom => &mut b.bottom,
            Self::Left => &mut b.left,
            Self::Right => &mut b.right,
        }
    }

    /// The cell across this side, and the side of it that touches.
    fn across(self, row: i32, col: i32) -> (i32, i32, Self) {
        match self {
            Self::Top => (row - 1, col, Self::Bottom),
            Self::Bottom => (row + 1, col, Self::Top),
            Self::Left => (row, col - 1, Self::Right),
            Self::Right => (row, col + 1, Self::Left),
        }
    }
}

impl BorderEdges {
    /// Whether the change is for this side of a cell of the range.
    fn has(self, range: CellRange, row: i32, col: i32, side: Side) -> bool {
        let outer = match side {
            Side::Top => row == range.top,
            Side::Bottom => row == range.bottom,
            Side::Left => col == range.left,
            Side::Right => col == range.right,
        };
        match self {
            Self::All => true,
            Self::Outside => outer,
            Self::Inside => !outer,
            Self::Top => outer && side == Side::Top,
            Self::Bottom => outer && side == Side::Bottom,
            Self::Left => outer && side == Side::Left,
            Self::Right => outer && side == Side::Right,
        }
    }
}

fn item(line: &CellEdge) -> Result<BorderItem> {
    let color = match &line.color {
        None => Color::None,
        Some(c) if is_hex_colour(c) => Color::Rgb(c.to_uppercase()),
        Some(_) => return Err(CalcError::Cell("colours are written #RRGGBB".into())),
    };
    let style = match line.style {
        LineStyle::Thin => BorderStyle::Thin,
        LineStyle::Medium => BorderStyle::Medium,
        LineStyle::Thick => BorderStyle::Thick,
        LineStyle::Dashed => BorderStyle::MediumDashed,
        LineStyle::Dotted => BorderStyle::SlantDashDot,
        LineStyle::Double => BorderStyle::Double,
    };
    Ok(BorderItem { style, color })
}

fn edge(item: Option<&BorderItem>) -> Option<CellEdge> {
    item.map(|i| CellEdge {
        style: match i.style {
            BorderStyle::Thin => LineStyle::Thin,
            BorderStyle::Medium => LineStyle::Medium,
            BorderStyle::Thick => LineStyle::Thick,
            BorderStyle::Double => LineStyle::Double,
            BorderStyle::Dotted | BorderStyle::SlantDashDot => LineStyle::Dotted,
            BorderStyle::MediumDashed
            | BorderStyle::MediumDashDot
            | BorderStyle::MediumDashDotDot => LineStyle::Dashed,
        },
        color: colour_hex(&i.color),
    })
}

/// A style's borders, `None` when it has no line.
pub(crate) fn borders_of(style: &Style) -> Option<CellBorders> {
    let b = &style.border;
    let borders = CellBorders {
        top: edge(b.top.as_ref()),
        bottom: edge(b.bottom.as_ref()),
        left: edge(b.left.as_ref()),
        right: edge(b.right.as_ref()),
    };
    (!borders.is_none()).then_some(borders)
}

/// Puts a pasted cell's borders in its style.
pub(crate) fn set_borders(style: &mut Style, borders: &CellBorders) -> Result<()> {
    for (line, side) in [
        (&borders.top, Side::Top),
        (&borders.bottom, Side::Bottom),
        (&borders.left, Side::Left),
        (&borders.right, Side::Right),
    ] {
        *side.of(&mut style.border) = line.as_ref().map(item).transpose()?;
    }
    Ok(())
}

/// `top`, `middle`, `bottom`, or `general` for the place's own.
pub(crate) fn vertical(word: &str) -> Result<VerticalAlignment> {
    Ok(match word {
        "general" => VerticalAlignment::Bottom,
        "top" => VerticalAlignment::Top,
        "middle" => VerticalAlignment::Center,
        "bottom" => VerticalAlignment::Justify,
        _ => {
            return Err(CalcError::Cell(format!(
                "unknown vertical alignment {word}"
            )));
        }
    })
}

/// The word for a style's vertical alignment, `None` when not set.
pub(crate) fn vertical_word(style: &Style) -> Option<String> {
    let word = match style.alignment.as_ref()?.vertical {
        VerticalAlignment::Bottom => return None,
        VerticalAlignment::Top => "top",
        VerticalAlignment::Center | VerticalAlignment::Distributed => "middle",
        VerticalAlignment::Justify => "bottom",
    };
    Some(word.to_owned())
}

impl CalcWorkbook {
    /// Puts lines on the edges of a range, or takes them away. The cells
    /// round the range lose their own line on an edge that changes, so the
    /// newest choice is the one that shows.
    pub(crate) fn border_range(
        &mut self,
        index: u32,
        range: CellRange,
        change: &BorderChange,
    ) -> Result<()> {
        let line = change.line.as_ref().map(item).transpose()?;
        for row in range.top..=range.bottom {
            for col in range.left..=range.right {
                let sides: Vec<Side> = Side::ALL
                    .into_iter()
                    .filter(|s| change.edges.has(range, row, col, *s))
                    .collect();
                if sides.is_empty() {
                    continue;
                }
                let mut style = self
                    .model
                    .get_style_for_cell(index, row, col)
                    .map_err(engine)?;
                for side in &sides {
                    side.of(&mut style.border).clone_from(&line);
                }
                self.model
                    .set_cell_style(index, row, col, &style)
                    .map_err(engine)?;
                for side in sides {
                    let (r, c, touching) = side.across(row, col);
                    if !range.contains(r, c) {
                        self.drop_edge(index, r, c, touching)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn drop_edge(&mut self, index: u32, row: i32, col: i32, side: Side) -> Result<()> {
        if Self::check_cell(row, col).is_err() {
            return Ok(());
        }
        let Ok(Some(mut style)) = self.model.get_cell_style_or_none(index, row, col) else {
            return Ok(());
        };
        if side.of(&mut style.border).take().is_none() {
            return Ok(());
        }
        self.model
            .set_cell_style(index, row, col, &style)
            .map_err(engine)
    }
}

// ---------------------------------------------------------------- the file

const STYLES: &str = "xl/styles.xml";
/// A `styles.xml` larger than this is left as it is.
const MAX_STYLES_BYTES: u64 = 64 * 1024 * 1024;

/// (in memory, in the file)
const OUT: [(&str, &str); 6] = [
    ("style=\"slantdashdot\"", "style=\"dotted\""),
    ("style=\"mediumdashed\"", "style=\"dashed\""),
    ("style=\"mediumdashdotdot\"", "style=\"mediumDashDotDot\""),
    ("style=\"mediumdashdot\"", "style=\"mediumDashDot\""),
    (" vertical=\"justify\"", " vertical=\"bottom\""),
    (" vertical=\"distributed\"", " vertical=\"center\""),
];

/// (in the file, in memory)
const IN: [(&str, &str); 9] = [
    ("style=\"dotted\"", "style=\"slantdashdot\""),
    ("style=\"slantDashDot\"", "style=\"slantdashdot\""),
    ("style=\"dashed\"", "style=\"mediumdashed\""),
    ("style=\"dashDot\"", "style=\"mediumdashed\""),
    ("style=\"dashDotDot\"", "style=\"mediumdashed\""),
    ("style=\"mediumDashed\"", "style=\"mediumdashed\""),
    ("style=\"mediumDashDot\"", "style=\"mediumdashdot\""),
    ("style=\"mediumDashDotDot\"", "style=\"mediumdashdotdot\""),
    (" vertical=\"bottom\"", " vertical=\"justify\""),
];

/// A workbook IronCalc wrote, with the names Excel knows.
pub(crate) fn to_file(bytes: Vec<u8>) -> Result<Vec<u8>> {
    match rename(&bytes, &OUT) {
        Ok(Some(out)) => Ok(out),
        Ok(None) => Ok(bytes),
        Err(e) => Err(CalcError::Xlsx(e.to_string())),
    }
}

/// A workbook's bytes with the names IronCalc knows; `None` when it needs
/// none, or can't be read (the import then says what is wrong).
pub(crate) fn from_file(bytes: &[u8]) -> Option<Vec<u8>> {
    rename(bytes, &IN).ok().flatten()
}

fn rename(bytes: &[u8], names: &[(&str, &str)]) -> zip::result::ZipResult<Option<Vec<u8>>> {
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let mut xml = String::new();
    {
        let styles = archive.by_name(STYLES)?;
        if styles.size() > MAX_STYLES_BYTES {
            return Ok(None);
        }
        styles.take(MAX_STYLES_BYTES).read_to_string(&mut xml)?;
    }
    if !names.iter().any(|(from, _)| xml.contains(from)) {
        return Ok(None);
    }
    for (from, to) in names {
        xml = xml.replace(from, to);
    }
    let mut out = zip::ZipWriter::new(Cursor::new(Vec::with_capacity(bytes.len())));
    for i in 0..archive.len() {
        let file = archive.by_index_raw(i)?;
        if file.name()? == STYLES {
            out.start_file(STYLES, zip::write::SimpleFileOptions::default())?;
            out.write_all(xml.as_bytes())?;
        } else {
            out.raw_copy_file(file)?;
        }
    }
    Ok(Some(out.finish()?.into_inner()))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use crate::{CellInput as I, FormatChange};

    fn line(style: LineStyle) -> CellEdge {
        CellEdge { style, color: None }
    }

    fn put(b: &mut CalcWorkbook, range: CellRange, edges: BorderEdges, line: Option<CellEdge>) {
        let change = FormatChange::Border(BorderChange { edges, line });
        b.format_range("Sheet1", range, &change).unwrap();
    }

    fn block() -> CellRange {
        CellRange {
            top: 2,
            left: 2,
            bottom: 3,
            right: 3,
        }
    }

    #[test]
    fn a_border_change_writes_the_edges_it_names() {
        let mut b = CalcWorkbook::new();
        put(
            &mut b,
            block(),
            BorderEdges::Outside,
            Some(line(LineStyle::Medium)),
        );
        let look = |b: &CalcWorkbook, r, c| b.look("Sheet1", r, c).borders.unwrap_or_default();
        let corner = look(&b, 2, 2);
        assert_eq!(corner.top, Some(line(LineStyle::Medium)));
        assert_eq!(corner.left, Some(line(LineStyle::Medium)));
        assert!(corner.bottom.is_none() && corner.right.is_none());
        put(
            &mut b,
            block(),
            BorderEdges::Inside,
            Some(line(LineStyle::Dotted)),
        );
        let corner = look(&b, 2, 2);
        assert_eq!(corner.bottom, Some(line(LineStyle::Dotted)));
        assert_eq!(corner.top, Some(line(LineStyle::Medium)));
        // Taking the line above away from the cells below takes it all.
        put(&mut b, CellRange::cell(4, 2), BorderEdges::Top, None);
        assert!(look(&b, 3, 2).bottom.is_none());
        assert!(look(&b, 3, 3).bottom.is_some());
        put(&mut b, block(), BorderEdges::All, None);
        assert!(b.look("Sheet1", 3, 3).is_plain());
        // The sheet's first cell has nothing above it.
        put(
            &mut b,
            CellRange::cell(1, 1),
            BorderEdges::All,
            Some(line(LineStyle::Thin)),
        );
        let bad = BorderChange {
            edges: BorderEdges::All,
            line: Some(CellEdge {
                style: LineStyle::Thin,
                color: Some("red".into()),
            }),
        };
        assert!(
            b.format_range("Sheet1", block(), &FormatChange::Border(bad))
                .is_err()
        );
    }

    #[test]
    fn looks_survive_a_save_with_names_excel_knows() {
        let mut b = CalcWorkbook::new();
        let styles = [
            LineStyle::Thin,
            LineStyle::Medium,
            LineStyle::Thick,
            LineStyle::Dashed,
            LineStyle::Dotted,
            LineStyle::Double,
        ];
        for (row, style) in (1..).zip(styles) {
            b.set_cell("Sheet1", row, 1, I::Text("x".into())).unwrap();
            let line = CellEdge {
                style,
                color: Some("#0B3D6B".into()),
            };
            put(
                &mut b,
                CellRange::cell(row, 1),
                BorderEdges::Left,
                Some(line),
            );
        }
        for (row, word) in (1..).zip(["top", "middle", "bottom"]) {
            b.format_range(
                "Sheet1",
                CellRange::cell(row, 1),
                &FormatChange::Vertical(word.into()),
            )
            .unwrap();
        }
        b.format_range(
            "Sheet1",
            CellRange::cell(4, 1),
            &FormatChange::TextColor(Some("#c00000".into())),
        )
        .unwrap();
        let looks = |b: &CalcWorkbook| (1..=6).map(|r| b.look("Sheet1", r, 1)).collect::<Vec<_>>();
        let before = looks(&b);
        assert_eq!(before[2].valign.as_deref(), Some("bottom"));
        assert_eq!(before[3].color.as_deref(), Some("#C00000"));
        let bytes = b.to_xlsx().unwrap();
        let mut xml = String::new();
        zip::ZipArchive::new(Cursor::new(&bytes))
            .unwrap()
            .by_name(STYLES)
            .unwrap()
            .read_to_string(&mut xml)
            .unwrap();
        for want in [
            "\"dashed\"",
            "\"dotted\"",
            "\"double\"",
            " vertical=\"bottom\"",
        ] {
            assert!(xml.contains(want), "{want}");
        }
        assert!(!xml.contains("mediumdashed") && !xml.contains("slantdashdot"));
        assert_eq!(looks(&CalcWorkbook::from_xlsx(&bytes).unwrap()), before);
    }
}
