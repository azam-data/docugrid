//! Finds the figures typed in a text (rule 5): `42%`, `Tk 1,250 crore`,
//! `৳ ১২,৫০০`. Numbers that say no result are ordinary and left out: dates,
//! years, times and periods, numbers of lists, sections, tables and rules,
//! codes, and counts up to ten. What is left out by mistake only goes without
//! a warning, so where a number could be either, it is left out.

use std::ops::Range;

/// A figure as it is typed.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Figure {
    /// As it stands in the text, with its currency and unit.
    pub shown: String,
    /// The number itself, without its sign.
    value: f64,
    /// What its unit makes of it: 100,000 for lakh, 0.01 for a percentage.
    scale: f64,
    /// Digits after the point.
    decimals: i32,
}

/// The least digits a rounded figure needs to be taken for a cell's value:
/// some cell or other rounds to nearly every number of two digits.
const ROUNDED_DIGITS: usize = 3;
/// Longer whole numbers without separators are codes, such as an account's.
const MAX_PLAIN_DIGITS: usize = 8;
/// Counts up to here are ordinary: "all 4 branches".
const MAX_COUNT: f64 = 10.0;

const PERCENT: &[&str] = &["%", "٪", "percent", "per cent", "pct", "শতাংশ"];
const SCALES: &[(&str, f64)] = &[
    ("thousand", 1e3),
    ("k", 1e3),
    ("হাজার", 1e3),
    ("lakhs", 1e5),
    ("lakh", 1e5),
    ("lacs", 1e5),
    ("lac", 1e5),
    ("লাখ", 1e5),
    ("লক্ষ", 1e5),
    ("million", 1e6),
    ("mn", 1e6),
    ("m", 1e6),
    ("crores", 1e7),
    ("crore", 1e7),
    ("cr", 1e7),
    ("কোটি", 1e7),
    ("billion", 1e9),
    ("bn", 1e9),
    ("b", 1e9),
    ("trillion", 1e12),
    ("tn", 1e12),
];
/// Written before or after an amount.
const CURRENCIES: &[&str] = &[
    "৳",
    "$",
    "€",
    "£",
    "¥",
    "₹",
    "tk",
    "taka",
    "টাকা",
    "bdt",
    "usd",
    "eur",
    "gbp",
    "inr",
    "rs",
    "dollars",
    "euros",
];
/// A number before one of these is a period or a time.
const PERIODS: &[&str] = &[
    "second",
    "seconds",
    "minute",
    "minutes",
    "hour",
    "hours",
    "day",
    "days",
    "week",
    "weeks",
    "month",
    "months",
    "quarter",
    "quarters",
    "year",
    "years",
    "am",
    "pm",
    "a.m",
    "p.m",
    "o'clock",
    "দিন",
    "দিনের",
    "সপ্তাহ",
    "মাস",
    "মাসের",
    "বছর",
    "বছরের",
    "ঘণ্টা",
    "মিনিট",
];
const MONTHS: &[&str] = &[
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "jan",
    "feb",
    "mar",
    "apr",
    "jun",
    "jul",
    "aug",
    "sep",
    "sept",
    "oct",
    "nov",
    "dec",
    "জানুয়ারি",
    "ফেব্রুয়ারি",
    "মার্চ",
    "এপ্রিল",
    "মে",
    "জুন",
    "জুলাই",
    "আগস্ট",
    "সেপ্টেম্বর",
    "অক্টোবর",
    "নভেম্বর",
    "ডিসেম্বর",
];
/// A number after one of these is its name: "Table 12", "IFRS 16".
const NAMED: &[&str] = &[
    "table",
    "tables",
    "figure",
    "figures",
    "fig",
    "figs",
    "chart",
    "charts",
    "section",
    "sections",
    "chapter",
    "chapters",
    "page",
    "pages",
    "part",
    "appendix",
    "annex",
    "note",
    "notes",
    "item",
    "items",
    "article",
    "clause",
    "rule",
    "rules",
    "paragraph",
    "para",
    "line",
    "row",
    "rows",
    "column",
    "step",
    "phase",
    "stage",
    "level",
    "tier",
    "pillar",
    "version",
    "circular",
    "no",
    "nos",
    "number",
    "basel",
    "ifrs",
    "ias",
    "iso",
    "bas",
    "bfrs",
    "isa",
    "top",
    "fy",
    "windows",
    "room",
    "house",
    "road",
    "floor",
    "gate",
    "act",
    "ordinance",
    "সারণি",
    "ধারা",
    "পৃষ্ঠা",
    "অধ্যায়",
    "নং",
];

/// The value of a digit of any of the scripts reports are written in.
fn digit(c: char) -> Option<char> {
    let zero = match c {
        '0'..='9' => '0',
        '০'..='৯' => '০',
        '٠'..='٩' => '٠',
        '۰'..='۹' => '۰',
        '०'..='९' => '०',
        _ => return None,
    };
    char::from_digit(u32::from(c) - u32::from(zero), 10)
}

fn is_dash(c: char) -> bool {
    matches!(c, '-' | '–' | '−' | '\u{2011}')
}

/// Part of a word: a letter, or a vowel sign or joiner of Bangla or Arabic.
fn in_word(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '\u{0980}'..='\u{09FF}' | '\u{064B}'..='\u{065F}')
}

/// The text as letters, with places in it.
struct Text {
    chars: Vec<char>,
}

impl Text {
    fn at(&self, i: usize) -> Option<char> {
        self.chars.get(i).copied()
    }

    fn is_digit(&self, i: usize) -> bool {
        self.at(i).is_some_and(|c| digit(c).is_some())
    }

    fn slice(&self, r: Range<usize>) -> String {
        self.chars[r].iter().collect()
    }

    /// Past the spaces at `i`.
    fn past_spaces(&self, mut i: usize) -> usize {
        while self.at(i).is_some_and(char::is_whitespace) {
            i += 1;
        }
        i
    }

    /// The word at `i`, in small letters, and its end.
    fn word_after(&self, i: usize) -> (String, usize) {
        let end = (i..self.chars.len())
            .find(|&j| !in_word(self.chars[j]) || self.is_digit(j))
            .unwrap_or(self.chars.len());
        (self.slice(i..end).to_lowercase(), end)
    }

    /// The word that ends at `end`, spaces and a full stop between them left
    /// out ("Fig. 3"), in small letters, and its start.
    fn word_before(&self, end: usize) -> (String, usize) {
        let mut end = end;
        while end > 0 && (self.chars[end - 1].is_whitespace() || self.chars[end - 1] == '.') {
            end -= 1;
        }
        let start = (0..end)
            .rev()
            .find(|&j| !in_word(self.chars[j]) || self.is_digit(j))
            .map_or(0, |j| j + 1);
        (self.slice(start..end).to_lowercase(), start)
    }

    /// The end of the number at `start`: digits with `,` and `.` in them.
    fn number_end(&self, start: usize) -> usize {
        let mut i = start;
        loop {
            while self.is_digit(i) {
                i += 1;
            }
            let joined = matches!(self.at(i), Some(',' | '.' | '٫' | '٬')) && self.is_digit(i + 1);
            if !joined {
                return i;
            }
            i += 1;
        }
    }

    /// Whether the number at `start` is in an address, a file name or a
    /// mail address.
    fn in_address(&self, start: usize) -> bool {
        let space = |i: &usize| self.chars[*i].is_whitespace();
        let from = (0..start).rev().find(space).map_or(0, |i| i + 1);
        let to = (start..self.chars.len()).find(space);
        let word = self.slice(from..to.unwrap_or(self.chars.len()));
        word.contains("://") || word.contains("www.") || word.contains(['@', '\\'])
    }

    /// The unit right after a number that ends at `end`, from `list`: the
    /// place in the list, and its end. A sign can stand against the number; a
    /// word must be whole.
    fn unit(&self, end: usize, list: &[&str]) -> Option<(usize, usize)> {
        let from = self.past_spaces(end);
        list.iter().enumerate().find_map(|(n, unit)| {
            let to = from + unit.chars().count();
            let whole =
                !unit.ends_with(char::is_alphanumeric) || self.at(to).is_none_or(|c| !in_word(c));
            let same = self.chars.get(from..to)?.iter().collect::<String>();
            // A letter on its own after a space is a word: "42 B Road".
            let own = unit.len() > 1 || from == end;
            (whole && own && same.to_lowercase() == *unit).then_some((n, to))
        })
    }

    /// Where the currency before a number at `start` begins.
    fn currency_before(&self, start: usize) -> Option<usize> {
        let end = (0..start).rev().find(|&i| !self.chars[i].is_whitespace())?;
        if CURRENCIES.contains(&self.chars[end].to_string().as_str()) {
            return Some(end);
        }
        // "Tk. 500", but not "... in USD. 2026 was".
        let stop = self.chars[end] == '.';
        let (word, from) = self.word_before(start);
        let short = ["tk", "rs"].contains(&word.as_str());
        (CURRENCIES.contains(&word.as_str()) && (short || !stop)).then_some(from)
    }
}

/// The number typed as `raw`, its digits after the point, and whether it has
/// thousands separators; `None` for `3.2.1`.
fn read(raw: &str) -> Option<(f64, i32, bool)> {
    let mut plain = String::new();
    let mut commas = false;
    for c in raw.chars() {
        match c {
            ',' | '٬' => commas = true,
            '.' | '٫' => plain.push('.'),
            c => plain.push(digit(c)?),
        }
    }
    let decimals = plain.split_once('.').map_or(0, |(_, d)| d.len());
    let value = plain.parse().ok()?;
    Some((value, i32::try_from(decimals).ok()?, commas))
}

fn is_year(value: f64, decimals: i32, commas: bool) -> bool {
    (1900.0..=2100.0).contains(&value) && decimals == 0 && !commas
}

/// The figures typed in `text`.
pub(crate) fn figures(text: &str) -> Vec<Figure> {
    let text = Text {
        chars: text.chars().collect(),
    };
    let mut out = Vec::new();
    let mut i = 0;
    // The end of the last number that was a name, as in "Tables 12 and 13".
    let mut named = None;
    while i < text.chars.len() {
        if !text.is_digit(i) {
            i += 1;
            continue;
        }
        let start = i;
        let mut end = text.number_end(start);
        let mut parts: Vec<Range<usize>> = Vec::new();
        parts.push(start..end);
        let mut mixed = false;
        // Dates, times, ratios and ranges are one: 2026-12-31, 10:30, 5-7%.
        while let Some(c) = text.at(end)
            && (is_dash(c) || matches!(c, ':' | '/'))
            && text.is_digit(end + 1)
        {
            mixed |= !is_dash(c);
            let next = end + 1;
            end = text.number_end(next);
            parts.push(next..end);
        }
        i = end;
        if let Some(found) = token(&text, &parts, mixed, &mut named) {
            i = i.max(found.1);
            out.extend(found.0);
        }
        // The letters of a code go with it: 5G2, 4x4.
        while text.at(i).is_some_and(in_word) {
            i += 1;
        }
    }
    out
}

/// The figures in one number, or two of a range, and where they end; `None`
/// when it is an ordinary number.
fn token(
    text: &Text,
    parts: &[Range<usize>],
    mixed: bool,
    named: &mut Option<usize>,
) -> Option<(Vec<Figure>, usize)> {
    let (start, end) = (parts.first()?.start, parts.last()?.end);
    if mixed || parts.len() > 2 || text.in_address(start) {
        return None;
    }
    let currency = text.currency_before(start);
    let before = start.checked_sub(1).and_then(|i| text.at(i));
    if currency.is_none() && before.is_some_and(in_word) {
        return None;
    }
    let read: Vec<_> = parts
        .iter()
        .map(|p| read(&text.slice(p.clone())))
        .collect::<Option<_>>()?;

    let mut shown = currency.unwrap_or(start)..end;
    let mut scale = 1.0;
    let scales: Vec<&str> = SCALES.iter().map(|(s, _)| *s).collect();
    if let Some((_, to)) = text.unit(end, PERCENT) {
        scale = 0.01;
        shown.end = to;
    } else if let Some((n, to)) = text.unit(end, &scales) {
        scale = SCALES[n].1;
        shown.end = to;
    }
    if let Some((_, to)) = text.unit(shown.end, CURRENCIES) {
        shown.end = to;
    }
    let bare = shown == (start..end);
    if bare && is_ordinary(text, parts, &read, named) {
        return None;
    }
    let (_, word_end) = text.word_after(shown.end);
    if text.is_digit(word_end) && word_end > shown.end {
        return None;
    }
    let to = shown.end;
    let shown = text.slice(shown);
    let all = read.iter().map(|&(value, decimals, _)| Figure {
        shown: shown.clone(),
        value,
        scale,
        decimals,
    });
    Some((all.collect(), to))
}

/// Whether a number without a unit is one that says no result.
fn is_ordinary(
    text: &Text,
    parts: &[Range<usize>],
    read: &[(f64, i32, bool)],
    named: &mut Option<usize>,
) -> bool {
    let (start, end) = (parts[0].start, parts[parts.len() - 1].end);
    let (value, decimals, commas) = read[0];
    let whole = read.iter().all(|r| r.1 == 0);

    // "Table 12", and "Tables 12 and 13" from the one before.
    let (word, _) = text.word_before(start);
    let goes_on = named.is_some_and(|from| {
        let between = text.slice(from..start);
        [",", "and", "&", "to", "or", "ও"].contains(&between.trim())
    });
    let is_name = NAMED.contains(&word.as_str()) || text.at(start.wrapping_sub(1)) == Some('#');
    if is_name || goes_on {
        *named = Some(end);
        return true;
    }
    // A code: COVID-19, 0171, 20264411001, 3.0.1 (which doesn't read).
    let joined = start > 1 && is_dash(text.chars[start - 1]) && in_word(text.chars[start - 2]);
    let code = parts.iter().zip(read).any(|(p, r)| {
        let len = p.len();
        text.at(p.start).and_then(digit) == Some('0') && len > 1 && r.1 == 0
            || len > MAX_PLAIN_DIGITS && r.1 == 0 && !r.2
    });
    // 401(k), '26, and groups as in a phone number: 912 3456 7890.
    let (gap_before, gap_after) = (start.wrapping_sub(2), text.past_spaces(end));
    let grouped = start > 1 && text.chars[start - 1].is_whitespace() && text.is_digit(gap_before)
        || gap_after > end && text.is_digit(gap_after);
    let clause = text.at(end) == Some('(') && text.at(end + 1).is_some_and(char::is_alphabetic);
    let short_year = matches!(text.at(start.wrapping_sub(1)), Some('\'' | '’')) && end - start == 2;
    if joined || code || grouped || clause || short_year {
        return true;
    }
    // A year, 2025-26, or a day of a month.
    let day = whole && read.iter().all(|r| r.0 <= 31.0);
    if is_year(value, decimals, commas) || day && MONTHS.contains(&word.as_str()) {
        return true;
    }
    // Against the number: 31st, 5G, 1080p, 90-day; or the next word.
    let hyphen = text.at(end).is_some_and(is_dash);
    let next = if hyphen {
        end + 1
    } else {
        text.past_spaces(end)
    };
    let (after, _) = text.word_after(next);
    let against = next == end && !after.is_empty();
    if against {
        let ordinal = ["st", "nd", "rd", "th"].contains(&after.as_str());
        let letter = after.chars().count() == 1 && after != "x";
        if ordinal || letter || text.chars[end].is_uppercase() {
            return true;
        }
    }
    if PERIODS.contains(&after.as_str()) || day && MONTHS.contains(&after.as_str()) {
        return true;
    }
    // Growth of so many times is a result, however small.
    if after == "x" || after == "times" {
        return false;
    }
    if whole && read.iter().all(|r| r.0 <= MAX_COUNT) {
        return true;
    }
    // The number of a list item or a heading: "12. Notes", "3.2 Loans".
    let first = text.past_spaces(0) == start;
    let marked = matches!(text.at(end), Some('.' | ')'));
    let heading = decimals > 0 && !against && text.at(next).is_some_and(char::is_uppercase);
    if first && (marked || heading) {
        return true;
    }
    // "(12)", "[12]": a reference.
    let open = start.checked_sub(1).and_then(|i| text.at(i));
    let closed = text.at(end);
    whole
        && value < 100.0
        && matches!(
            (open, closed),
            (Some('('), Some(')')) | (Some('['), Some(']'))
        )
}

impl Figure {
    /// A value of a chart, as it would be typed.
    pub(crate) fn of_value(value: f64) -> Self {
        let shown = value.to_string();
        let decimals = shown.split_once('.').map_or(0, |(_, d)| d.len());
        Self {
            value: value.abs(),
            scale: 1.0,
            decimals: i32::try_from(decimals).unwrap_or(i32::MAX),
            shown,
        }
    }

    /// The figures that say the same have the same key, however they are
    /// written: `1,250` and `1250.0`, not `42` and `42%`.
    pub(crate) fn key(&self) -> (u64, u64) {
        (self.value.to_bits(), self.scale.to_bits())
    }

    /// Whether it is the number `of` in the data: that number, or it rounded
    /// as the figure is written. A table in crore has 1,245 where the text
    /// has "1,245 crore", and one of percentages 12.5 or 0.125 for "12.5%".
    pub(crate) fn is(&self, of: f64) -> bool {
        self.fits(of, self.digits() >= ROUNDED_DIGITS)
    }

    /// Whether `of` could be shown as this figure, however few its digits.
    pub(crate) fn may_show(&self, of: f64) -> bool {
        self.fits(of, true)
    }

    fn fits(&self, of: f64, rounded: bool) -> bool {
        let of = of.abs();
        [1.0, self.scale].iter().any(|scale| {
            let of = of / scale;
            let near = if rounded {
                // Half of the last digit, and a little for halves that no
                // binary number is.
                0.5 * 10f64.powi(-self.decimals) * (1.0 + 1e-9)
            } else {
                0.0
            };
            (of - self.value).abs() <= near.max(self.value * 1e-12)
        })
    }

    /// How many digits it says: 3 for `0.125` and `1,250`.
    fn digits(&self) -> usize {
        let all = format!(
            "{:.*}",
            usize::try_from(self.decimals).unwrap_or(0),
            self.value
        );
        let all: String = all.chars().filter(char::is_ascii_digit).collect();
        let kept = all.trim_start_matches('0');
        if self.decimals == 0 {
            kept.trim_end_matches('0').len()
        } else {
            kept.len()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(text: &str) -> Vec<String> {
        figures(text).into_iter().map(|f| f.shown).collect()
    }

    #[test]
    fn figures_are_found() {
        for (text, found) in [
            ("Profit grew 42% this year.", vec!["42%"]),
            ("Profit fell by -4.5 percent", vec!["4.5 percent"]),
            (
                "Loans are Tk 1,250 crore, up from Tk. 980.",
                vec!["Tk 1,250 crore", "Tk. 980"],
            ),
            (
                "Loans are ৳ ১২,৫০০ কোটি এবং ৪২% বেশি",
                vec!["৳ ১২,৫০০ কোটি", "৪২%"],
            ),
            ("USD 5m and 3bn, $7", vec!["USD 5m", "3bn", "$7"]),
            ("We have 137 branches in 2026.", vec!["137"]),
            ("Growth of 5-7% is expected", vec!["5-7%", "5-7%"]),
            ("Assets are 3x those of 2020, or 4 times", vec!["3", "4"]),
            ("A spread of 250 bps", vec!["250"]),
            ("Total: 98,450.75.", vec!["98,450.75"]),
            ("12.5 is the ratio", vec!["12.5"]),
            ("Deposits may 420 come in", vec!["420"]),
        ] {
            assert_eq!(shown(text), found, "{text}");
        }
    }

    #[test]
    fn ordinary_numbers_are_left_out() {
        for text in [
            "On 31 December 2026, and December 30",
            "2026-12-31, 31/12/2026, 31.12.2026 at 10:30 or 9 am",
            "FY2025-26, Q4 2026 and 2025–26",
            "a 90-day loan over 12 months, 365 days",
            "See Table 12, Section 3.2 and page 41",
            "Tables 12, 13 and 14; Figs. 21 to 25",
            "IFRS 16, Basel 3, ISO 27001, Circular No. 27",
            "3.2 Loans and advances",
            "12. The board met",
            "14) Next item",
            "all 4 branches and the 10 offices",
            "the 21st meeting, 5G, B2B, COVID-19, LCR30",
            "Call 01712-345678 or +880-2-9511",
            "account 20264411001",
            "https://example.com/2024/137 or a137@example.com",
            "as they say (12) and [31]",
            "১২ ডিসেম্বর ২০২৬, ৩০ দিন",
            "4x4, 1920x1080 and 1080p",
            "Meeting ID 912 3456 7890, a 401(k) plan, Q3'26",
        ] {
            assert_eq!(shown(text), Vec::<String>::new(), "{text}");
        }
    }

    #[test]
    fn a_figure_is_the_data_s_when_it_shows_a_value_there() {
        let is = |text: &str, value: f64| figures(text)[0].is(value);
        assert!(is("1,250.5", 1250.5));
        assert!(is("12.4%", 0.12418));
        assert!(is("12.4%", 12.418));
        assert!(is("down 12.4%", -0.124));
        assert!(is("Tk 1,245 crore", 1245.3));
        assert!(is("Tk 1.25 million", 1_250_400.0));
        assert!(is("42%", 0.42));
        // Rounded to two digits could be chance; its cell must show it so.
        assert!(!is("42%", 0.4213));
        assert!(figures("42%")[0].may_show(0.4213));
        assert!(!is("12.5%", 0.124));
        assert!(!is("1,300", 1250.0));
    }

    #[test]
    fn the_same_figure_has_the_same_key() {
        let key = |t: &str| figures(t)[0].key();
        assert_eq!(key("1,250 loans"), key("1250.0 loans"));
        assert_eq!(key("৪২%"), key("42 percent"));
        assert_ne!(key("42 loans"), key("42%"));
    }
}
