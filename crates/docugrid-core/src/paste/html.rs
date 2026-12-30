//! Reads the HTML of a copy into a plain tree of names, attributes and text.
//! Nothing in it is run, fetched or kept as HTML: `read.rs` makes the
//! report's own blocks of the few parts it knows, and all else goes.
//!
//! It reads what Word, Excel, browsers and DocuGrid itself put on the
//! clipboard, and doesn't fail on anything else: a part it can't make out
//! is text or is left out.

/// How deep elements stand in each other; the content of deeper ones goes to
/// the last one above.
const MAX_DEPTH: usize = 200;

/// Elements without an end tag.
const VOID: [&str; 15] = [
    "area", "base", "br", "col", "embed", "frame", "hr", "img", "input", "link", "meta", "param",
    "source", "track", "wbr",
];

/// Elements whose content is text up to their end tag, tags in it too.
const RAW: [&str; 8] = [
    "script", "style", "title", "textarea", "xmp", "iframe", "noembed", "noframes",
];

/// Those that end a paragraph they start in.
const ENDS_PARAGRAPH: [&str; 32] = [
    "address",
    "article",
    "aside",
    "blockquote",
    "center",
    "details",
    "dialog",
    "div",
    "dl",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hr",
    "main",
    "nav",
    "ol",
    "p",
    "pre",
    "section",
    "summary",
    "table",
    "ul",
    "menu",
];

pub(super) const ROOT: usize = 0;

#[derive(Debug, Clone)]
pub(super) enum Child {
    Text(String),
    Element(usize),
}

#[derive(Debug, Default, Clone)]
pub(super) struct Element {
    /// In lower case; empty for the root.
    pub tag: String,
    pub attrs: Vec<(String, String)>,
    pub children: Vec<Child>,
}

impl Element {
    pub fn attr(&self, name: &str) -> Option<&str> {
        let mut all = self.attrs.iter();
        all.find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    pub fn has_class(&self, class: &str) -> bool {
        self.classes().any(|c| c == class)
    }

    pub fn classes(&self) -> impl Iterator<Item = &str> {
        self.attr("class").unwrap_or("").split_ascii_whitespace()
    }
}

/// Elements by number; `ROOT` is the body, with its attributes.
#[derive(Debug)]
pub(super) struct Tree {
    pub elements: Vec<Element>,
}

impl Tree {
    pub fn parse(html: &str) -> Self {
        let mut parser = Parser {
            tree: Self {
                elements: vec![Element::default()],
            },
            open: vec![ROOT],
            in_head: false,
        };
        parser.run(html);
        parser.tree
    }

    /// The elements right inside `at`.
    pub fn inside(&self, at: usize) -> Vec<usize> {
        let children = self.elements[at].children.iter();
        children
            .filter_map(|c| match c {
                Child::Element(e) => Some(*e),
                Child::Text(_) => None,
            })
            .collect()
    }

    /// Whether `test` is true of an element in `at`, however deep.
    pub fn any(&self, at: usize, test: &impl Fn(&Element) -> bool) -> bool {
        let inside = self.inside(at);
        let mut each = inside.into_iter();
        each.any(|e| test(&self.elements[e]) || self.any(e, test))
    }

    /// All the text in `at`.
    pub fn text(&self, at: usize) -> String {
        let mut out = String::new();
        self.add_text(at, &mut out);
        out
    }

    fn add_text(&self, at: usize, out: &mut String) {
        for child in &self.elements[at].children {
            match child {
                Child::Text(t) => out.push_str(t),
                Child::Element(e) => self.add_text(*e, out),
            }
        }
    }
}

struct Parser {
    tree: Tree,
    /// The elements that are open, from the root in.
    open: Vec<usize>,
    in_head: bool,
}

impl Parser {
    fn run(&mut self, html: &str) {
        let mut rest = html;
        while let Some(at) = rest.find('<') {
            self.text(&rest[..at]);
            rest = &rest[at..];
            rest = self.markup(rest);
        }
        self.text(rest);
    }

    fn tag_at(&self, i: usize) -> &str {
        &self.tree.elements[self.open[i]].tag
    }

    fn here(&mut self) -> &mut Element {
        let at = self.open.last().copied().unwrap_or(ROOT);
        &mut self.tree.elements[at]
    }

    fn text(&mut self, raw: &str) {
        if raw.is_empty() {
            return;
        }
        let text = unescape(raw);
        if let Some(Child::Text(before)) = self.here().children.last_mut() {
            before.push_str(&text);
        } else {
            self.here().children.push(Child::Text(text));
        }
    }

    /// What starts with `<` at the start of `s`; answers what comes after.
    fn markup<'a>(&mut self, s: &'a str) -> &'a str {
        let after = &s[1..];
        if let Some(comment) = after.strip_prefix("!--") {
            return comment.find("-->").map_or("", |end| &comment[end + 3..]);
        }
        // Word writes `<![if …]>` and `<?xml … >` too.
        if after.starts_with(['!', '?']) {
            return after.find('>').map_or("", |end| &after[end + 1..]);
        }
        if let Some(end) = after.strip_prefix('/')
            && end.starts_with(|c: char| c.is_ascii_alphabetic())
        {
            let stop = end.find('>').unwrap_or(end.len());
            let name = end[..stop].split(|c: char| c.is_whitespace() || c == '/');
            let name = name.into_iter().next().unwrap_or("").to_ascii_lowercase();
            self.end(&name);
            return end.get(stop + 1..).unwrap_or("");
        }
        if !after.starts_with(|c: char| c.is_ascii_alphabetic()) {
            self.text("<");
            return after;
        }
        let (element, closed, rest) = start_tag(after);
        let tag = element.tag.clone();
        if RAW.contains(&tag.as_str()) {
            return self.raw(element, rest);
        }
        self.start(element, closed);
        rest
    }

    /// An element whose content is not markup.
    fn raw<'a>(&mut self, mut element: Element, rest: &'a str) -> &'a str {
        let close = format!("</{}", element.tag);
        let bytes = rest.as_bytes();
        let end = (0..bytes.len()).find(|&i| {
            bytes[i] == b'<'
                && bytes
                    .get(i..i + close.len())
                    .is_some_and(|b| b.eq_ignore_ascii_case(close.as_bytes()))
        });
        let content = &rest[..end.unwrap_or(rest.len())];
        element.children.push(Child::Text(content.to_owned()));
        self.add(element);
        let after = end.map_or("", |i| &rest[i..]);
        after.find('>').map_or("", |i| &after[i + 1..])
    }

    fn add(&mut self, element: Element) -> usize {
        let new = self.tree.elements.len();
        self.tree.elements.push(element);
        self.here().children.push(Child::Element(new));
        new
    }

    fn start(&mut self, element: Element, closed: bool) {
        let tag = element.tag.as_str();
        match tag {
            "html" => return,
            "head" => self.in_head = true,
            "body" => {
                self.leave_head();
                self.tree.elements[ROOT].attrs = element.attrs;
                return;
            }
            _ => {}
        }
        let of_head = ["head", "meta", "link", "base", "xml", "object"].contains(&tag);
        if self.in_head && !of_head && !tag.contains(':') && !self.is_open("xml") {
            self.leave_head();
        }
        self.end_before(tag);
        let empty = VOID.contains(&tag) || (closed && (tag.contains(':') || self.is_open("svg")));
        let new = self.add(element);
        if !empty && self.open.len() < MAX_DEPTH {
            self.open.push(new);
        }
    }

    fn is_open(&self, tag: &str) -> bool {
        (0..self.open.len()).any(|i| self.tag_at(i) == tag)
    }

    fn leave_head(&mut self) {
        if self.in_head {
            self.in_head = false;
            self.end("head");
        }
    }

    /// Ends the elements that a new `tag` can't stand in.
    fn end_before(&mut self, tag: &str) {
        if ENDS_PARAGRAPH.contains(&tag) {
            self.end_in("p", &["table", "td", "th", "caption", "button"]);
        }
        match tag {
            "li" => self.end_in("li", &["ul", "ol", "menu", "table", "td", "th"]),
            "dt" | "dd" => {
                self.end_in("dt", &["dl", "table", "td", "th"]);
                self.end_in("dd", &["dl", "table", "td", "th"]);
            }
            "td" | "th" => {
                self.end_in("td", &["tr", "table"]);
                self.end_in("th", &["tr", "table"]);
            }
            "tr" => self.end_in("tr", &["table"]),
            "thead" | "tbody" | "tfoot" => {
                for part in ["thead", "tbody", "tfoot", "tr", "caption", "colgroup"] {
                    self.end_in(part, &["table"]);
                }
            }
            "option" => self.end_in("option", &["select"]),
            _ => {}
        }
    }

    /// Ends the innermost `tag` that is open, if none of `walls` is inside.
    fn end_in(&mut self, tag: &str, walls: &[&str]) {
        for i in (1..self.open.len()).rev() {
            let name = self.tag_at(i);
            if name == tag {
                self.open.truncate(i);
                return;
            }
            if walls.contains(&name) {
                return;
            }
        }
    }

    fn end(&mut self, tag: &str) {
        match tag {
            "head" => self.in_head = false,
            "body" | "html" => return,
            _ => {}
        }
        // A cell's content can't end what the table stands in.
        let walls: &[&str] = match tag {
            "table" => &[],
            "tr" | "td" | "th" | "thead" | "tbody" | "tfoot" => &["table"],
            _ => &["td", "th", "table"],
        };
        self.end_in(tag, walls);
    }
}

/// A start tag, after its `<`: the element, whether it ends with `/>`, and
/// what comes after it.
fn start_tag(s: &str) -> (Element, bool, &str) {
    let name_end = s.find(|c: char| c.is_whitespace() || c == '>' || c == '/');
    let name_end = name_end.unwrap_or(s.len());
    let mut element = Element {
        tag: s[..name_end].to_ascii_lowercase(),
        ..Element::default()
    };
    let mut rest = &s[name_end..];
    let mut closed = false;
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('>') {
            return (element, closed, after);
        }
        if let Some(after) = rest.strip_prefix('/') {
            closed = true;
            rest = after;
            continue;
        }
        if rest.is_empty() {
            return (element, closed, rest);
        }
        closed = false;
        // A name starts with any sign, `=` too.
        let first = rest.chars().next().map_or(1, char::len_utf8);
        let end = rest[first..].find(|c: char| c.is_whitespace() || matches!(c, '=' | '>' | '/'));
        let end = end.map_or(rest.len(), |i| i + first);
        let name = rest[..end].to_ascii_lowercase();
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            if let Some(quote) = after.chars().next().filter(|c| matches!(c, '"' | '\'')) {
                let inner = &after[1..];
                let end = inner.find(quote);
                value = &inner[..end.unwrap_or(inner.len())];
                rest = end.map_or("", |i| &inner[i + 1..]);
            } else {
                let end = after.find(|c: char| c.is_whitespace() || c == '>');
                let end = end.unwrap_or(after.len());
                (value, rest) = after.split_at(end);
            }
        }
        if element.attr(&name).is_none() {
            element.attrs.push((name, unescape(value)));
        }
    }
}

/// `text` with its `&…;` as the signs they stand for.
fn unescape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let end = rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '#');
        let name = &rest[..end.unwrap_or(rest.len())];
        if let Some(c) = sign(name) {
            out.push(c);
            rest = &rest[name.len()..];
            rest = rest.strip_prefix(';').unwrap_or(rest);
        } else {
            out.push('&');
        }
    }
    out.push_str(rest);
    out
}

fn sign(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let hex = number.strip_prefix(['x', 'X']);
        let code = match hex {
            Some(hex) => u32::from_str_radix(hex, 16),
            None => number.parse(),
        }
        .ok()?;
        return match code {
            // Windows letters, as every browser reads them.
            0x80..=0x9f => WINDOWS.chars().nth(usize::try_from(code - 0x80).ok()?),
            code => char::from_u32(code).filter(|c| *c != '\0'),
        };
    }
    if let Some(i) = LATIN.split(' ').position(|n| n == name) {
        return char::from_u32(0xa0 + u32::try_from(i).ok()?);
    }
    NAMED.iter().find(|(n, _)| *n == name).map(|(_, c)| *c)
}

/// The signs of the codes 128 to 159 on Windows.
const WINDOWS: &str = "€\u{81}‚ƒ„…†‡ˆ‰Š‹Œ\u{8d}Ž\u{8f}\u{90}‘’“”•–—˜™š›œ\u{9d}žŸ";

/// The names of the signs from 160 to 255.
const LATIN: &str = "nbsp iexcl cent pound curren yen brvbar sect uml copy ordf laquo not shy reg macr deg plusmn sup2 sup3 acute micro para middot cedil sup1 ordm raquo frac14 frac12 frac34 iquest Agrave Aacute Acirc Atilde Auml Aring AElig Ccedil Egrave Eacute Ecirc Euml Igrave Iacute Icirc Iuml ETH Ntilde Ograve Oacute Ocirc Otilde Ouml times Oslash Ugrave Uacute Ucirc Uuml Yacute THORN szlig agrave aacute acirc atilde auml aring aelig ccedil egrave eacute ecirc euml igrave iacute icirc iuml eth ntilde ograve oacute ocirc otilde ouml divide oslash ugrave uacute ucirc uuml yacute thorn yuml";

const NAMED: [(&str, char); 63] = [
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("ndash", '–'),
    ("mdash", '—'),
    ("lsquo", '‘'),
    ("rsquo", '’'),
    ("sbquo", '‚'),
    ("ldquo", '“'),
    ("rdquo", '”'),
    ("bdquo", '„'),
    ("lsaquo", '‹'),
    ("rsaquo", '›'),
    ("bull", '•'),
    ("hellip", '…'),
    ("dagger", '†'),
    ("Dagger", '‡'),
    ("permil", '‰'),
    ("prime", '′'),
    ("Prime", '″'),
    ("euro", '€'),
    ("trade", '™'),
    ("ensp", '\u{2002}'),
    ("emsp", '\u{2003}'),
    ("thinsp", '\u{2009}'),
    ("zwnj", '\u{200c}'),
    ("zwj", '\u{200d}'),
    ("lrm", '\u{200e}'),
    ("rlm", '\u{200f}'),
    ("OElig", 'Œ'),
    ("oelig", 'œ'),
    ("Scaron", 'Š'),
    ("scaron", 'š'),
    ("Yuml", 'Ÿ'),
    ("fnof", 'ƒ'),
    ("circ", 'ˆ'),
    ("tilde", '˜'),
    ("larr", '←'),
    ("uarr", '↑'),
    ("rarr", '→'),
    ("darr", '↓'),
    ("harr", '↔'),
    ("rArr", '⇒'),
    ("hArr", '⇔'),
    ("minus", '−'),
    ("ne", '≠'),
    ("le", '≤'),
    ("ge", '≥'),
    ("asymp", '≈'),
    ("infin", '∞'),
    ("sum", '∑'),
    ("radic", '√'),
    ("part", '∂'),
    ("Delta", 'Δ'),
    ("Omega", 'Ω'),
    ("alpha", 'α'),
    ("beta", 'β'),
    ("sigma", 'σ'),
    ("mu", 'μ'),
    ("pi", 'π'),
    ("check", '✓'),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(tree: &Tree, at: usize) -> String {
        let e = &tree.elements[at];
        let inner: String = e
            .children
            .iter()
            .map(|c| match c {
                Child::Text(t) => t.clone(),
                Child::Element(i) => shown(tree, *i),
            })
            .collect();
        if at == ROOT {
            inner
        } else {
            format!("{}({inner})", e.tag)
        }
    }

    #[test]
    fn elements_end_where_a_browser_ends_them() {
        for (html, tree) in [
            ("<p>a<p>b", "p(a)p(b)"),
            ("<p>a<b>c</b></p>d", "p(ab(c))d"),
            (
                "<ul><li>a<li>b<ul><li>c</ul></ul>d",
                "ul(li(a)li(bul(li(c))))d",
            ),
            (
                "<table><tr><td>1<td>2<tr><td>3</table>x",
                "table(tr(td(1)td(2))tr(td(3)))x",
            ),
            (
                "<table><tr><td><p>a</b></div>b</td></tr></table>",
                "table(tr(td(p(ab))))",
            ),
            ("a<!-- <p>no</p> -->b<![if !x]>c<![endif]>", "abc"),
            ("<br/>x<br>y", "br()xbr()y"),
            (
                "<script>if (a<b) '<p>'</script>x",
                "script(if (a<b) '<p>')x",
            ),
            (
                "1 < 2 & 3 &lt; 4 &amp;amp; &eacute;&#8217;&#x9ac;&#150;&nope;",
                "1 < 2 & 3 < 4 &amp; é’ব–&nope;",
            ),
            (
                "<html><head><meta charset=x><style>p{}</style></head><body dir=rtl><p>a</body></html>",
                "head(meta()style(p{}))p(a)",
            ),
            ("<o:p/>x<P CLASS='a b'>y", "o:p()xp(y)"),
            ("<p", "p()"),
            ("</p></table>x", "x"),
        ] {
            assert_eq!(shown(&Tree::parse(html), ROOT), tree, "{html}");
        }
    }

    #[test]
    fn attributes_are_read_however_they_are_written() {
        let tree = Tree::parse(
            "<body lang=en><a HREF='https://a.b/?x=1&amp;y=2' class = \"m n\" hidden data-x=1>",
        );
        assert_eq!(tree.elements[ROOT].attr("lang"), Some("en"));
        let a = &tree.elements[1];
        assert_eq!(a.attr("href"), Some("https://a.b/?x=1&y=2"));
        assert!(a.has_class("n") && a.attr("hidden") == Some("") && a.attr("data-x") == Some("1"));
    }

    #[test]
    fn a_very_deep_copy_does_no_harm() {
        let tree = Tree::parse(&"<div>".repeat(100_000));
        assert_eq!(tree.elements.len(), 100_001);
        assert!(!tree.any(ROOT, &|e| e.tag == "p"));
    }
}
