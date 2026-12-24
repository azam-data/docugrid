//! Citations (Phase 11): the report's sources, how each is cited and the
//! reference list. Sources are kept and dropped by edits (`save_source`,
//! `remove_source`, `set_citation_style`), so undo works; this only reads.
//! And the terms of the index, which are marks on the text.

use docugrid_ast::{Citations, IndexItem, for_each_citation, index_items};

use super::Session;
use crate::host::Host;
use crate::ipc::{CitedSourceView, IndexTermView, Response};

impl IndexTermView {
    fn new(item: IndexItem) -> Self {
        Self {
            places: item.places.len(),
            subs: item.subs.into_iter().map(Self::new).collect(),
            term: item.term,
        }
    }
}

impl<H: Host> Session<H> {
    pub(super) fn index_terms(&self) -> Response {
        let items = index_items(self.doc.document());
        Response::IndexTerms {
            terms: items.into_iter().map(IndexTermView::new).collect(),
        }
    }

    pub(super) fn citations(&self) -> Response {
        let doc = self.doc.document();
        let cites = Citations::new(doc);
        let mut uses = vec![0usize; doc.sources.len()];
        for_each_citation(doc, |c| {
            if let Some(i) = doc.sources.iter().position(|s| s.id == c.source) {
                uses[i] += 1;
            }
        });
        let plain = |all| cites.entries(all).iter().map(|e| e.plain()).collect();
        Response::Citations {
            style: doc.citation_style,
            sources: doc
                .sources
                .iter()
                .enumerate()
                .map(|(i, s)| CitedSourceView {
                    source: s.clone(),
                    short: cites.short(i).to_string(),
                    uses: uses[i],
                })
                .collect(),
            list: plain(false),
            list_all: plain(true),
        }
    }
}
