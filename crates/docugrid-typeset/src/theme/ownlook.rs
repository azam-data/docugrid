//! The theme with a document's own changes on top (Phase MD): the documents
//! of a file share the theme, and each keeps what it does differently
//! ([`DocumentLook`]).

use std::borrow::Cow;

use docugrid_ast::{Color, DocumentLook, TypeChange};

use super::{HeadingSizes, Theme, Typography};
use crate::fonts::FAMILIES;

impl Theme {
    /// This theme as a document with these changes looks.
    #[must_use]
    pub fn with_look(&self, look: &DocumentLook) -> Cow<'_, Self> {
        if look.is_empty() {
            return Cow::Borrowed(self);
        }
        let mut theme = self.clone();
        theme.typography.take(&look.text);
        for (id, style) in &mut theme.styles {
            if let Some(change) = look.styles.get(id) {
                *style = change.over(style);
            }
        }
        Cow::Owned(theme)
    }
}

impl HeadingSizes {
    /// Whether Headings 4 to 6 follow Heading 3.
    fn follow(&self) -> bool {
        let [a, b, c, ..] = self.0;
        *self == Self::from_three([a, b, c])
    }

    /// These sizes with those in `own` on top; Headings 4 to 6 go on
    /// following Heading 3.
    fn with(&self, own: &[Option<f64>; 6]) -> Self {
        let mut sizes = self.0;
        let put = |sizes: &mut [f64; 6]| {
            for (size, own) in sizes.iter_mut().zip(own) {
                *size = own.unwrap_or(*size);
            }
        };
        put(&mut sizes);
        if self.follow() {
            let [a, b, c, ..] = sizes;
            sizes = Self::from_three([a, b, c]).0;
            put(&mut sizes);
        }
        Self(sizes)
    }

    /// The least that gives these sizes on top of the `file`'s.
    fn changes_from(&self, file: &Self) -> [Option<f64>; 6] {
        let mut own = [None; 6];
        // The last three after the first, which they may follow.
        for part in [0..3, 3..6] {
            let so_far = file.with(&own);
            for i in part {
                own[i] = (self.0[i] != so_far.0[i]).then_some(self.0[i]);
            }
        }
        own
    }
}

impl Typography {
    /// Puts a document's changes on top.
    fn take(&mut self, change: &TypeChange) {
        fn put(color: &mut String, own: Option<&Color>) {
            if let Some(own) = own {
                own.as_str().clone_into(color);
            }
        }
        if let Some(font) = &change.font {
            self.font = (font != FAMILIES[0]).then(|| font.clone());
        }
        self.hyphenate = change.hyphenate.unwrap_or(self.hyphenate);
        self.body_size_pt = change.body_size_pt.unwrap_or(self.body_size_pt);
        self.heading_size_pt = self.heading_size_pt.with(&change.heading_size_pt);
        put(&mut self.text_color, change.text_color.as_ref());
        put(&mut self.heading_color, change.heading_color.as_ref());
        put(&mut self.link_color, change.link_color.as_ref());
        put(&mut self.callout_fill, change.callout_fill.as_ref());
        self.number_headings = change.number_headings.unwrap_or(self.number_headings);
    }

    /// The least change that makes the `file`'s look as this, in the parts
    /// that a document can change.
    #[must_use]
    pub fn changes_from(&self, file: &Self) -> TypeChange {
        fn new<T: PartialEq>(own: T, file: &T) -> Option<T> {
            (own != *file).then_some(own)
        }
        let color = |own: &str, file: &str| {
            let differs = !own.eq_ignore_ascii_case(file);
            differs.then(|| Color::new(own).ok()).flatten()
        };
        let font = |t: &Self| t.font.clone().unwrap_or_else(|| FAMILIES[0].into());
        TypeChange {
            font: new(font(self), &font(file)),
            hyphenate: new(self.hyphenate, &file.hyphenate),
            body_size_pt: new(self.body_size_pt, &file.body_size_pt),
            heading_size_pt: self.heading_size_pt.changes_from(&file.heading_size_pt),
            text_color: color(&self.text_color, &file.text_color),
            heading_color: color(&self.heading_color, &file.heading_color),
            link_color: color(&self.link_color, &file.link_color),
            callout_fill: color(&self.callout_fill, &file.callout_fill),
            number_headings: new(self.number_headings, &file.number_headings),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(three: [f64; 3]) -> HeadingSizes {
        HeadingSizes::from_three(three)
    }

    #[test]
    fn headings_follow_what_the_document_leaves() {
        let file = sizes([17.0, 13.5, 11.5]);
        let own = sizes([20.0, 13.5, 9.0]);
        let change = own.changes_from(&file);
        assert_eq!(change, [Some(20.0), None, Some(9.0), None, None, None]);
        assert_eq!(file.with(&change), own);
        // Heading 2 is the file's still.
        assert_eq!(sizes([18.0, 15.0, 12.0]).with(&change).of(2), 15.0);

        let small = HeadingSizes([17.0, 13.5, 11.5, 11.0, 10.5, 8.0]);
        let change = small.changes_from(&file);
        assert_eq!(change, [None, None, None, None, None, Some(8.0)]);
        assert_eq!(file.with(&change), small);
        assert_eq!(small.with(&file.changes_from(&small)), file);
    }

    #[test]
    fn a_change_is_what_differs_and_no_more() {
        let mut file = Typography {
            font: Some("Lora".into()),
            ..Typography::default()
        };
        let own = Typography {
            font: None,
            text_color: "#000000".into(),
            heading_color: file.heading_color.to_lowercase(),
            ..file.clone()
        };
        let change = own.changes_from(&file);
        assert_eq!(change.font.as_deref(), Some("Noto Sans"));
        assert_eq!(change.heading_color, None);
        file.body_size_pt = 12.0;
        file.take(&change);
        assert_eq!(file.font, None);
        assert_eq!(
            (file.body_size_pt, file.text_color.as_str()),
            (12.0, "#000000")
        );
    }
}
