//! Text that runs on from one free-layout frame to the next (Phase 15).
//!
//! The text is written once, as a variable, and every frame of the chain is a
//! block with that variable and a label that says which part of it to show; our
//! Typst lays the text out over the frames (`typst-layout`'s seventh change).

use docugrid_ast::Frame;

/// The text of a chain of frames, as the frames of a section are written.
pub(super) struct LinkedText {
    /// The variable that holds it.
    pub(super) name: String,
    /// The end of its frames' labels: the text's width, the room in each
    /// frame and the first frame's id.
    sizes: String,
}

impl LinkedText {
    /// The `n`th text of its section, that runs through `chain`.
    pub(super) fn new(n: usize, chain: &[(usize, &Frame)]) -> Self {
        let heights: Vec<String> = chain.iter().map(|(_, f)| f.inner().1.to_string()).collect();
        let id = chain.first().map_or("", |(_, f)| f.id.as_str());
        Self {
            name: format!("dg-linked-{n}"),
            sizes: format!("{}:{}:{id}", text_width(chain), heights.join(".")),
        }
    }

    /// The content of the frame `links` after the first; `block` writes its
    /// box round the body it is given.
    pub(super) fn part(&self, links: usize, block: impl Fn(&str) -> String) -> String {
        format!("[#{} <dg-link:{links}:{}>]", block(&self.name), self.sizes)
    }
}

/// How wide a chain's text is set, in tenths of a millimetre: as its narrowest
/// frame has room for, since Typst sets a paragraph in one width.
pub(super) fn text_width(chain: &[(usize, &Frame)]) -> i32 {
    chain.iter().map(|(_, f)| f.inner().0).min().unwrap_or(10)
}
