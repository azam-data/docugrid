//! Citations and the reference list, made by DocuGrid itself (Phase 11).
//!
//! Typst's own bibliography reads its styles through `citationberg`, whose
//! XML parser has open advisories (see `deny.toml`), so the compiler never
//! uses it. The two styles here are written out in code instead:
//!
//! * author-date: "(Bangladesh Bank, 2023a, p. 4)"; the list sorted by
//!   author, year and title, with a hanging indent;
//! * numbered: "[3, p. 4]"; the list in the order works are first cited.
//!
//! Everything is worked out from the whole document at once, since a
//! citation's number or its "a" and "b" depend on the others.

use std::collections::HashMap;

use crate::model::{
    BlockContent, Citation, CitationStyle, Document, Inline, ListItem, Source, SourceKind,
};

/// A stretch of a reference list entry, in italics or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefRun {
    pub text: String,
    pub italic: bool,
}

/// One entry of the reference list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefEntry {
    /// Index into [`Document::sources`].
    pub source: usize,
    /// `[3]` in the numbered style.
    pub number: Option<String>,
    pub runs: Vec<RefRun>,
}

impl RefEntry {
    /// The entry as plain text, number included.
    #[must_use]
    pub fn plain(&self) -> String {
        let mut s = self.number.clone().map(|n| n + " ").unwrap_or_default();
        for r in &self.runs {
            s.push_str(&r.text);
        }
        s
    }
}

/// How each source of one document is cited.
#[derive(Debug, Clone)]
pub struct Citations<'a> {
    style: CitationStyle,
    sources: &'a [Source],
    /// Source key → index into `sources`.
    index: HashMap<&'a str, usize>,
    /// Per source: what goes before the pages, "Bangladesh Bank, 2023a" or "3".
    short: Vec<String>,
    /// Sources cited, in order of their first citation.
    cited: Vec<usize>,
}

impl<'a> Citations<'a> {
    /// Reads every citation of `doc` in reading order.
    #[must_use]
    pub fn new(doc: &'a Document) -> Self {
        let sources = doc.sources.as_slice();
        let index: HashMap<&str, usize> = sources
            .iter()
            .enumerate()
            .map(|(i, s)| (s.id.as_str(), i))
            .collect();
        let mut cited = Vec::new();
        let mut seen = vec![false; sources.len()];
        for_each_citation(doc, |c| {
            if let Some(&i) = index.get(c.source.as_str())
                && !seen[i]
            {
                seen[i] = true;
                cited.push(i);
            }
        });
        let short = match doc.citation_style {
            CitationStyle::Numbered => {
                let mut number = vec![0usize; sources.len()];
                let mut n = 0;
                for &i in cited.iter().chain(
                    (0..sources.len())
                        .filter(|i| !seen[*i])
                        .collect::<Vec<_>>()
                        .iter(),
                ) {
                    n += 1;
                    number[i] = n;
                }
                number.iter().map(ToString::to_string).collect()
            }
            CitationStyle::AuthorDate => author_date_labels(sources),
        };
        Self {
            style: doc.citation_style,
            sources,
            index,
            short,
            cited,
        }
    }

    /// The source a citation points at, if the report has it.
    #[must_use]
    pub fn source(&self, citation: &Citation) -> Option<&'a Source> {
        self.index
            .get(citation.source.as_str())
            .map(|&i| &self.sources[i])
    }

    /// The citation as it stands in the text; `None` when its source is
    /// not in the report.
    #[must_use]
    pub fn cite(&self, citation: &Citation) -> Option<String> {
        let &i = self.index.get(citation.source.as_str())?;
        Some(cite_label(
            self.style,
            &self.short[i],
            citation.pages.as_deref(),
        ))
    }

    /// What goes before the pages for source `index` (the UI writes the
    /// rest, with [`cite_label`]'s rules).
    #[must_use]
    pub fn short(&self, index: usize) -> &str {
        &self.short[index]
    }

    /// Whether source `index` is cited anywhere.
    #[must_use]
    pub fn is_cited(&self, index: usize) -> bool {
        self.cited.contains(&index)
    }

    /// The reference list: the sources cited, or `all` of them.
    #[must_use]
    pub fn entries(&self, all: bool) -> Vec<RefEntry> {
        let mut list: Vec<usize> = if all {
            let mut l = self.cited.clone();
            l.extend((0..self.sources.len()).filter(|i| !self.cited.contains(i)));
            l
        } else {
            self.cited.clone()
        };
        if self.style == CitationStyle::AuthorDate {
            list.sort_by_cached_key(|&i| {
                let s = &self.sources[i];
                (
                    sort_name(s),
                    s.year.unwrap_or(u16::MAX),
                    self.short[i].clone(),
                )
            });
        } else {
            list.sort_by_key(|&i| self.short[i].parse::<usize>().unwrap_or(usize::MAX));
        }
        list.into_iter().map(|i| self.entry(i)).collect()
    }

    fn entry(&self, i: usize) -> RefEntry {
        let s = &self.sources[i];
        let mut runs = Vec::new();
        let mut push = |text: String, italic: bool| {
            if !text.is_empty() {
                runs.push(RefRun { text, italic });
            }
        };
        let title_italic = s.kind != SourceKind::Article;
        let container = s
            .container
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty());
        let publisher = s
            .publisher
            .as_deref()
            .map(str::trim)
            .filter(|c| !c.is_empty());
        let names = full_names(&s.authors);
        match self.style {
            CitationStyle::AuthorDate => {
                let year = format!("({})", year_label(&self.short[i], s.year));
                if names.is_empty() {
                    push(stop(s.title.trim()), title_italic);
                    push(format!(" {year}."), false);
                } else {
                    push(format!("{} {year}. ", names), false);
                    push(stop(s.title.trim()), title_italic);
                }
                if let Some(c) = container {
                    push(" ".into(), false);
                    push(stop(c), !title_italic);
                }
                if let Some(p) = publisher {
                    push(format!(" {}", stop(p)), false);
                }
            }
            CitationStyle::Numbered => {
                if !names.is_empty() {
                    push(format!("{names}, "), false);
                }
                push(s.title.trim().to_string(), title_italic);
                if let Some(c) = container {
                    push(", ".into(), false);
                    push(c.to_string(), !title_italic);
                }
                if let Some(p) = publisher {
                    push(format!(", {p}"), false);
                }
                let year = s.year.map_or_else(|| "n.d.".to_string(), |y| y.to_string());
                push(format!(", {year}."), false);
            }
        }
        if let Some(url) = &s.url {
            push(format!(" {url}"), false);
        }
        RefEntry {
            source: i,
            number: (self.style == CitationStyle::Numbered).then(|| format!("[{}]", self.short[i])),
            runs,
        }
    }
}

/// A citation in the text from its short form: "(Bangladesh Bank, 2023,
/// p. 4)" or "[3, p. 4]".
#[must_use]
pub fn cite_label(style: CitationStyle, short: &str, pages: Option<&str>) -> String {
    let pages = pages.map(str::trim).filter(|p| !p.is_empty()).map(|p| {
        if p.contains(['-', '–', ',']) {
            format!("pp. {p}")
        } else {
            format!("p. {p}")
        }
    });
    let inner = match pages {
        Some(p) => format!("{short}, {p}"),
        None => short.to_string(),
    };
    match style {
        CitationStyle::AuthorDate => format!("({inner})"),
        CitationStyle::Numbered => format!("[{inner}]"),
    }
}

/// Every citation in reading order: blocks, list items, captions,
/// footnotes.
pub fn for_each_citation(doc: &Document, mut f: impl FnMut(&Citation)) {
    fn inlines(list: &[Inline], f: &mut dyn FnMut(&Citation)) {
        for i in list.iter().filter(|i| !i.is_deleted()) {
            match i {
                Inline::Citation(c) => f(c),
                Inline::Footnote { inlines: inner, .. } => inlines(inner, f),
                _ => {}
            }
        }
    }
    fn items(list: &[ListItem], f: &mut dyn FnMut(&Citation)) {
        for it in list {
            inlines(&it.inlines, f);
            items(&it.children, f);
        }
    }
    for s in &doc.sections {
        for b in s.blocks.iter().filter(|b| !b.is_gone()) {
            match &b.content {
                BlockContent::Paragraph { inlines: l, .. }
                | BlockContent::Heading { inlines: l, .. } => inlines(l, &mut f),
                BlockContent::List { items: l, .. } => items(l, &mut f),
                BlockContent::Table { caption, .. }
                | BlockContent::Chart { caption, .. }
                | BlockContent::Image { caption, .. } => inlines(caption, &mut f),
                _ => {}
            }
        }
    }
}

impl Document {
    /// Sources cited that the report doesn't have, each once.
    #[must_use]
    pub fn broken_citations(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for_each_citation(self, |c| {
            let id = c.source.as_str();
            if !self.sources.iter().any(|s| s.id == c.source) && !out.iter().any(|o| o == id) {
                out.push(id.to_string());
            }
        });
        out
    }
}

/// The family name: before the comma, or the whole name (an organisation).
fn family(name: &str) -> &str {
    name.split_once(',').map_or(name, |(f, _)| f).trim()
}

/// The authors as cited: "Rahman", "Rahman and Akter", "Rahman et al.";
/// the title when there are none.
fn cited_names(s: &Source) -> String {
    let names: Vec<&str> = s
        .authors
        .iter()
        .map(|a| family(a))
        .filter(|a| !a.is_empty())
        .collect();
    match names.as_slice() {
        [] => short_title(&s.title),
        [one] => (*one).to_string(),
        [a, b] => format!("{a} and {b}"),
        [a, ..] => format!("{a} et al."),
    }
}

/// A title shortened to its first words, for a citation.
fn short_title(title: &str) -> String {
    let words: Vec<&str> = title.split_whitespace().collect();
    if words.len() <= 6 {
        words.join(" ")
    } else {
        format!("{}…", words[..5].join(" "))
    }
}

/// All the authors, as written: "A", "A and B", "A, B and C".
fn full_names(authors: &[String]) -> String {
    let names: Vec<&str> = authors
        .iter()
        .map(|a| a.trim())
        .filter(|a| !a.is_empty())
        .collect();
    match names.split_last() {
        None => String::new(),
        Some((last, [])) => (*last).to_string(),
        Some((last, rest)) => format!("{} and {last}", rest.join("; ")),
    }
}

fn sort_name(s: &Source) -> String {
    cited_names(s).to_lowercase()
}

/// The year as cited: from the short form ("Bangladesh Bank, 2023a"), so
/// the letter comes with it.
fn year_label(short: &str, year: Option<u16>) -> String {
    short.rsplit_once(", ").map_or_else(
        || year.map_or_else(|| "n.d.".into(), |y| y.to_string()),
        |(_, y)| y.to_string(),
    )
}

/// Ends a part of an entry with a full stop, unless it has one.
fn stop(s: &str) -> String {
    if s.ends_with(['.', '?', '!']) {
        s.to_string()
    } else {
        format!("{s}.")
    }
}

/// "Rahman, 2023", with "a", "b" when the same names and year are cited
/// for two works (in order of title).
fn author_date_labels(sources: &[Source]) -> Vec<String> {
    let names: Vec<String> = sources.iter().map(cited_names).collect();
    let years: Vec<String> = sources
        .iter()
        .map(|s| s.year.map_or_else(|| "n.d.".into(), |y| y.to_string()))
        .collect();
    let mut groups: HashMap<(String, &str), Vec<usize>> = HashMap::new();
    for i in 0..sources.len() {
        groups
            .entry((names[i].to_lowercase(), years[i].as_str()))
            .or_default()
            .push(i);
    }
    let mut out: Vec<String> = (0..sources.len())
        .map(|i| format!("{}, {}", names[i], years[i]))
        .collect();
    for group in groups.values_mut().filter(|g| g.len() > 1) {
        group.sort_by_key(|&i| sources[i].title.to_lowercase());
        for (n, &i) in group.iter().enumerate().take(26) {
            let letter = char::from(b'a' + u8::try_from(n).unwrap_or(0));
            let sep = if years[i] == "n.d." { "-" } else { "" };
            out[i] = format!("{}, {}{sep}{letter}", names[i], years[i]);
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::model::{Block, BlockId, ParagraphStyle, Section, SectionId, SourceId};

    fn source(id: &str, authors: &[&str], title: &str, year: Option<u16>) -> Source {
        Source {
            id: SourceId::new(id).unwrap(),
            kind: SourceKind::Report,
            authors: authors.iter().map(|a| (*a).to_string()).collect(),
            title: title.into(),
            year,
            container: None,
            publisher: None,
            url: None,
        }
    }

    fn cite(id: &str, pages: Option<&str>) -> Inline {
        Inline::Citation(Citation {
            track: crate::Track::NONE,
            source: SourceId::new(id).unwrap(),
            pages: pages.map(Into::into),
        })
    }

    fn doc(inlines: Vec<Inline>, sources: Vec<Source>, style: CitationStyle) -> Document {
        Document {
            schema_version: crate::SCHEMA_VERSION,
            title: "T".into(),
            sections: vec![Section {
                id: SectionId::new("s").unwrap(),
                master_page: "Report Body".into(),
                title: None,
                columns: None,
                canvas: None,
                blocks: vec![Block {
                    id: BlockId::new("b").unwrap(),
                    dir: crate::Direction::Auto,
                    lang: None,
                    span: None,
                    sidebar: None,
                    format: Default::default(),
                    track: Default::default(),
                    content: BlockContent::Paragraph {
                        style: ParagraphStyle::Normal,
                        align: crate::Align::Start,
                        inlines,
                    },
                }],
            }],
            comments: vec![],
            saved_texts: vec![],
            sources,
            citation_style: style,
            endnotes_at: crate::EndnotePlace::Report,
            track_changes: false,
            details: crate::DocumentDetails::default(),
            settings: Vec::new(),
            look: Default::default(),
            sample_data: Vec::new(),
        }
    }

    fn sources() -> Vec<Source> {
        vec![
            source(
                "bb1",
                &["Bangladesh Bank"],
                "Monetary Policy Statement",
                Some(2023),
            ),
            source("bb2", &["Bangladesh Bank"], "Annual Report", Some(2023)),
            source(
                "ra",
                &["Rahman, Azam", "Akter, Nila"],
                "Liquidity in Dhaka",
                Some(2021),
            ),
            source("et", &["Khan, A", "Roy, B", "Das, C"], "Basel III", None),
            source(
                "none",
                &[],
                "Guidelines on Risk Based Capital Adequacy",
                Some(2014),
            ),
        ]
    }

    #[test]
    fn author_date_cites_with_letters_and_pages() {
        let d = doc(
            vec![
                cite("bb1", Some("4")),
                cite("bb2", None),
                cite("ra", Some("10-12")),
                cite("et", None),
                cite("none", None),
                cite("gone", None),
            ],
            sources(),
            CitationStyle::AuthorDate,
        );
        let c = Citations::new(&d);
        let label = |id: &str, p: Option<&str>| match cite(id, p) {
            Inline::Citation(x) => c.cite(&x),
            _ => None,
        };
        assert_eq!(
            label("bb1", Some("4")).unwrap(),
            "(Bangladesh Bank, 2023b, p. 4)"
        );
        assert_eq!(label("bb2", None).unwrap(), "(Bangladesh Bank, 2023a)");
        assert_eq!(
            label("ra", Some("10-12")).unwrap(),
            "(Rahman and Akter, 2021, pp. 10-12)"
        );
        assert_eq!(label("et", None).unwrap(), "(Khan et al., n.d.)");
        assert_eq!(
            label("none", None).unwrap(),
            "(Guidelines on Risk Based Capital Adequacy, 2014)"
        );
        assert_eq!(label("gone", None), None);
        let list: Vec<String> = c.entries(false).iter().map(RefEntry::plain).collect();
        assert_eq!(
            list,
            [
                "Bangladesh Bank (2023a). Annual Report.",
                "Bangladesh Bank (2023b). Monetary Policy Statement.",
                "Guidelines on Risk Based Capital Adequacy. (2014).",
                "Khan, A; Roy, B and Das, C (n.d.). Basel III.",
                "Rahman, Azam and Akter, Nila (2021). Liquidity in Dhaka.",
            ]
        );
    }

    #[test]
    fn numbered_follows_the_first_citation() {
        let mut list = sources();
        list[2].kind = SourceKind::Article;
        list[2].container = Some("Journal of Banking".into());
        list[2].url = Some(crate::Link::new("https://example.org/a").unwrap());
        let d = doc(
            vec![cite("ra", Some("3")), cite("bb1", None), cite("ra", None)],
            list,
            CitationStyle::Numbered,
        );
        let c = Citations::new(&d);
        let Inline::Citation(x) = cite("ra", Some("3")) else {
            unreachable!()
        };
        assert_eq!(c.cite(&x).unwrap(), "[1, p. 3]");
        let cited = c.entries(false);
        assert_eq!(cited.len(), 2);
        assert_eq!(
            cited[0].plain(),
            "[1] Rahman, Azam and Akter, Nila, Liquidity in Dhaka, Journal of Banking, 2021. https://example.org/a"
        );
        assert!(
            cited[0]
                .runs
                .iter()
                .any(|r| r.italic && r.text == "Journal of Banking")
        );
        assert_eq!(
            cited[1].plain(),
            "[2] Bangladesh Bank, Monetary Policy Statement, 2023."
        );
        let all = c.entries(true);
        assert_eq!(all.len(), 5);
        assert_eq!(all[2].number.as_deref(), Some("[3]"));
        assert!(!c.is_cited(1) && c.is_cited(0));
    }
}
