//! Changes to the report's theme: the document font, headers and footers,
//! and Page setup (Phase WP). The theme is a part of the file beside the
//! document, so its undo steps are kept here, each placed after the
//! document step it followed: `undo` and `redo` walk both in order.
//!
//! What one document changes of the look for itself (Phase MD) is in the
//! document ([`DocumentLook`]), and so in its own undo.

use std::borrow::Cow;
use std::collections::BTreeSet;

use docugrid_ast::{
    AssetRef, Command, Document, DocumentLook, History, OwnStyle, SectionId, StyleChange, StyleId,
    Transaction,
};
use docugrid_typeset::Theme;
use docugrid_typeset::theme::{
    MAX_MASTER_PAGES, MasterPage, Running, RunningPair, RunningPart, ThemeError,
};

use super::{OpenDoc, Result, Session, pcfonts};
use crate::host::Host;
use crate::ipc::{LookScope, PageSetup, ReportLook, Response, RunningPages, RunningPlace};

/// Most theme changes that can be undone.
const THEME_UNDO_DEPTH: usize = 100;

/// One change to the theme that can be undone or redone.
struct ThemeStep {
    label: String,
    /// The theme to go back to (undo), or forward to (redo).
    theme: Theme,
    /// [`History::position`] just after the step.
    at: usize,
    /// The step also made the document edit just before `at`.
    with_edit: bool,
}

/// The theme's undo and redo stacks (session only).
#[derive(Default)]
pub(super) struct ThemeHistory {
    undo: Vec<ThemeStep>,
    redo: Vec<ThemeStep>,
    /// [`History::applied`] when `redo` was last added to; a document edit
    /// since then means nothing can be redone.
    redo_applied: u64,
}

impl ThemeHistory {
    /// Label of the theme step that the next undo reverses, if it is one.
    pub(super) fn undo_label(&self, document: &History) -> Option<&str> {
        self.undo
            .last()
            .filter(|s| s.at == document.position())
            .map(|s| s.label.as_str())
    }

    /// Label of the theme step that the next redo makes again, if it is one.
    pub(super) fn redo_label(&self, document: &History) -> Option<&str> {
        self.redo
            .last()
            .filter(|s| {
                self.redo_applied == document.applied()
                    && s.at == document.position() + usize::from(s.with_edit)
            })
            .map(|s| s.label.as_str())
    }

    /// Whether a step here is half of one that also edited the document.
    pub(super) fn has_edits(&self) -> bool {
        self.undo.iter().chain(&self.redo).any(|s| s.with_edit)
    }

    fn push(&mut self, step: ThemeStep) {
        self.redo.clear();
        self.undo.push(step);
        if self.undo.len() > THEME_UNDO_DEPTH {
            self.undo.remove(0);
        }
    }

    /// Forgets steps that came after the document's present position: Calc's
    /// undo took back the document step they followed.
    pub(super) fn forget_later(&mut self, document: &History) {
        self.undo.retain(|s| s.at <= document.position());
    }
}

const NO_SUCH_STYLE: &str = "That style is no longer in the report.";

impl OpenDoc {
    /// The theme that `document` is laid out with: the file's, with the
    /// document's own changes on top.
    pub(super) fn theme_of(&self, document: &Document) -> Cow<'_, Theme> {
        self.theme.with_look(&document.look)
    }

    /// The font families beyond the bundled ones that `document` names.
    pub(super) fn wanted_families(&self, document: &Document) -> BTreeSet<String> {
        pcfonts::wanted_families(document, &self.theme_of(document))
    }

    /// Whether text of the file, or a change of a document's own, still
    /// names the style `id`.
    fn names_style(&self, id: &StyleId) -> bool {
        let mut documents = self.package.documents();
        documents.any(|(_, d)| d.named_styles().contains(id))
    }
}

impl<H: Host> Session<H> {
    /// Sets the document font (body text and headings). `None`: Noto Sans.
    pub(super) fn set_document_font(
        &mut self,
        font: Option<String>,
        scope: LookScope,
    ) -> Result<Response> {
        let look = ReportLook {
            font: Some(font.unwrap_or_default()),
            ..ReportLook::default()
        };
        self.change_type("Document font", look, scope)
    }

    /// Hyphenates the report's long English words, or not (Phase WP).
    pub(super) fn set_hyphenation(&mut self, on: bool, scope: LookScope) -> Result<Response> {
        let look = ReportLook {
            hyphenate: Some(on),
            ..ReportLook::default()
        };
        self.change_type("Hyphenation", look, scope)
    }

    /// Changes the font, sizes and colours of the report's text and
    /// headings, and whether headings are numbered (Phase 12).
    pub(super) fn set_report_look(
        &mut self,
        look: ReportLook,
        scope: LookScope,
    ) -> Result<Response> {
        self.change_type("Report look", look, scope)
    }

    /// Puts `look` in the theme, or in the open document what of it differs
    /// from the theme. One undo step.
    fn change_type(&mut self, label: &str, look: ReportLook, scope: LookScope) -> Result<Response> {
        if let Some(font) = look.font.as_deref().filter(|f| !f.is_empty()) {
            self.check_font(font)?;
        }
        let mut theme = match scope {
            LookScope::File => self.doc.theme.clone(),
            LookScope::Document => self.doc.theme_of(self.doc.document()).into_owned(),
        };
        look.apply_to(&mut theme.typography);
        theme.validate().map_err(|e| e.to_string())?;
        match scope {
            LookScope::File => self.change_theme(label, theme, None)?,
            LookScope::Document => {
                let mut own = self.doc.document().look.clone();
                own.text = theme.typography.changes_from(&self.doc.theme.typography);
                self.change_look(label, own)?;
            }
        }
        Ok(self.document_response())
    }

    /// Makes `look` what the open document changes of the file's look, as
    /// one step of its undo. Nothing happens when it is that already.
    fn change_look(&mut self, label: &str, look: DocumentLook) -> Result<()> {
        if look == self.doc.document().look {
            return Ok(());
        }
        let look = Box::new(look);
        let edit = Transaction::single(label, Command::SetLook { look });
        let document = self.doc.package.document_mut();
        self.doc
            .history
            .apply(document, edit)
            .map_err(|e| e.to_string())?;
        self.doc.changes.mark();
        Ok(())
    }

    /// Makes the file's style `id` look as `style` in the open document
    /// alone (Phase MD).
    pub(super) fn change_style_here(
        &mut self,
        id: Option<StyleId>,
        style: &OwnStyle,
    ) -> Result<Response> {
        let id = id.ok_or(
            "A new style is always for the whole file. Add it there, then change how it looks in this document.",
        )?;
        let file = self.doc.theme.styles.get(&id).ok_or(NO_SUCH_STYLE)?;
        if file.kind != style.kind || file.name != style.name.trim() {
            return Err("A style has the same name and kind in the whole file. Only its look can differ in one document.".into());
        }
        style
            .validate(&format!("styles.{id}"))
            .map_err(|e| e.to_string())?;
        let change = StyleChange::between(file, style);
        let mut look = self.doc.document().look.clone();
        if change.is_empty() {
            look.styles.remove(&id);
        } else {
            look.styles.insert(id, change);
        }
        self.change_look("Change a style here", look)?;
        Ok(self.document_response())
    }

    /// Takes back the open document's changes to the file's style `style`,
    /// or without one to the report's look (Phase MD).
    pub(super) fn follow_file_look(&mut self, style: Option<&StyleId>) -> Result<Response> {
        let mut look = self.doc.document().look.clone();
        match style {
            Some(id) => {
                look.styles.remove(id);
            }
            None => look.text = docugrid_ast::TypeChange::default(),
        }
        self.change_look("Back to the file's look", look)?;
        Ok(self.document_response())
    }

    /// Changes the report's own style `id`, or adds a new one (Phase 12).
    pub(super) fn save_style(
        &mut self,
        id: Option<StyleId>,
        mut style: OwnStyle,
    ) -> Result<Response> {
        style.name = style.name.trim().to_owned();
        let mut theme = self.doc.theme.clone();
        let (id, label) = match id {
            Some(id) => {
                let old = theme.styles.get(&id).ok_or(NO_SUCH_STYLE)?;
                if old.kind != style.kind {
                    return Err("A style for paragraphs can't become one for words, or the other way round. Make a new one.".into());
                }
                (id, "Change a style")
            }
            None => {
                // Not one that text still names from a style taken away.
                let id = StyleId::from_name(&style.name, |id| {
                    theme.styles.contains_key(id) || self.doc.names_style(id)
                });
                (id, "New style")
            }
        };
        let name = style.name.to_lowercase();
        if theme
            .styles
            .iter()
            .any(|(other, s)| *other != id && s.name.to_lowercase() == name)
        {
            return Err(format!(
                "There is already a style called {}. Give this one another name.",
                style.name
            ));
        }
        theme.styles.insert(id, style);
        docugrid_ast::validate_styles(&theme.styles).map_err(|e| e.to_string())?;
        self.change_theme(label, theme, None)?;
        Ok(self.document_response())
    }

    /// Takes a style away. The text goes on naming it, which says nothing,
    /// so undo brings back everything it did.
    pub(super) fn remove_style(&mut self, id: &StyleId) -> Result<Response> {
        let mut theme = self.doc.theme.clone();
        theme.styles.remove(id).ok_or(NO_SUCH_STYLE)?;
        self.change_theme("Delete a style", theme, None)?;
        Ok(self.document_response())
    }

    /// Replaces Master Page `master_page`'s header or footer (Phase 10
    /// part 3) on `pages`.
    pub(super) fn set_running(
        &mut self,
        master_page: &str,
        part: RunningPlace,
        pages: RunningPages,
        running: Running,
    ) -> Result<Response> {
        let mut theme = self.doc.theme.clone();
        let mp = theme
            .master_pages
            .get_mut(master_page)
            .ok_or(NO_SUCH_PAGE)?;
        let own = "This master page has no header and footer of its own for those pages. Turn that on in page setup first.";
        let (header, footer) = match pages {
            RunningPages::Other => (&mut mp.header, &mut mp.footer),
            RunningPages::First => mp.first_page.as_mut().map(both).ok_or(own)?,
            RunningPages::Even => mp.even_pages.as_mut().map(both).ok_or(own)?,
        };
        let label = match part {
            RunningPlace::Header => {
                *header = running;
                "Header"
            }
            RunningPlace::Footer => {
                *footer = running;
                "Footer"
            }
        };
        self.check_pictures(&theme)?;
        theme.validate().map_err(|e| e.to_string())?;
        self.change_theme(label, theme, None)?;
        Ok(self.document_response())
    }

    /// Every picture that the master pages show must be in the report.
    fn check_pictures(&self, theme: &Theme) -> Result<()> {
        match theme_pictures(theme).find(|a| self.doc.assets.get(a).is_none()) {
            Some(_) => Err("That picture is not in this report. Add it first.".into()),
            None => Ok(()),
        }
    }

    /// Changes Master Page `master_page`, or with `new_name` a copy of it
    /// under that name, and with `section` puts that section on the page.
    /// `all_pages` is set on every Master Page first. One undo step.
    pub(super) fn set_page_setup(
        &mut self,
        master_page: &str,
        setup: PageSetup,
        new_name: Option<String>,
        section: Option<&str>,
        all_pages: Option<PageSetup>,
    ) -> Result<Response> {
        let mut theme = self.doc.theme.clone();
        if let Some(all) = all_pages {
            if all.label.is_some() {
                return Err("Master pages can't all have the same name.".into());
            }
            for page in theme.master_pages.values_mut() {
                all.clone().apply_to(page);
            }
        }
        let mut page = theme
            .master_pages
            .get(master_page)
            .cloned()
            .ok_or(NO_SUCH_PAGE)?;
        let old_name = page.label.clone();
        setup.apply_to(&mut page);
        let copy = new_name.is_some();
        let key = match new_name {
            Some(name) => {
                if theme.master_pages.len() >= MAX_MASTER_PAGES {
                    return Err(format!(
                        "A report can have at most {MAX_MASTER_PAGES} master pages."
                    ));
                }
                page.label = name;
                free_key(&theme, &page.label)
            }
            None => master_page.to_owned(),
        };
        page.label = page.label.trim().to_owned();
        // A page that keeps its name may share it, as a template can have it.
        if (copy || page.label != old_name) && name_taken(&theme, &key, &page) {
            return Err(format!(
                "There is already a master page called {}. Give this one another name.",
                page.label
            ));
        }
        theme.master_pages.insert(key.clone(), page);
        self.check_pictures(&theme)?;
        theme.validate().map_err(|e| in_words(&e))?;
        let edit = section.map(|id| self.put_on_page(id, key)).transpose()?;
        self.change_theme("Page setup", theme, edit.flatten())?;
        Ok(self.document_response())
    }

    /// The edit that puts section `id` on Master Page `key`; `None` when it
    /// is there already.
    fn put_on_page(&self, id: &str, key: String) -> Result<Option<Command>> {
        let id = SectionId::new(id).map_err(|e| e.to_string())?;
        let section = self
            .doc
            .document()
            .sections
            .iter()
            .find(|s| s.id == id)
            .ok_or("That section is no longer in the document.")?;
        Ok(
            (section.master_page != key).then(|| Command::UpdateSection {
                section: id,
                master_page: key,
                title: section.title.clone(),
            }),
        )
    }

    /// Makes `theme`, already checked, the report's theme, together with
    /// `edit`: one undo step. Nothing happens when neither changes anything.
    fn change_theme(&mut self, label: &str, theme: Theme, edit: Option<Command>) -> Result<()> {
        if theme == self.doc.theme && edit.is_none() {
            return Ok(());
        }
        let with_edit = edit.is_some();
        if let Some(command) = edit {
            let doc = self.doc.package.document_mut();
            self.doc
                .history
                .apply(doc, Transaction::single(label, command))
                .map_err(|e| format!("edit refused: {e}"))?;
        } else {
            // Typing goes on in a step of its own, after this one.
            self.doc.history.seal_step();
            self.doc.history.clear_redo();
        }
        let before = std::mem::replace(&mut self.doc.theme, theme);
        self.doc.theme_history.push(ThemeStep {
            label: label.to_owned(),
            theme: before,
            at: self.doc.history.position(),
            with_edit,
        });
        self.doc.changes.mark();
        Ok(())
    }

    /// Undoes the last step when it is the theme's; `false` when it isn't.
    pub(super) fn undo_theme(&mut self) -> Result<bool> {
        let d = &mut self.doc;
        if d.theme_history.undo_label(&d.history).is_none() {
            return Ok(false);
        }
        let Some(mut step) = d.theme_history.undo.pop() else {
            return Ok(false);
        };
        if step.with_edit {
            d.history
                .undo(d.package.document_mut())
                .map_err(|e| e.to_string())?;
        }
        std::mem::swap(&mut d.theme, &mut step.theme);
        if d.theme_history.redo_applied != d.history.applied() {
            d.theme_history.redo.clear();
            d.theme_history.redo_applied = d.history.applied();
        }
        d.theme_history.redo.push(step);
        d.changes.mark();
        Ok(true)
    }

    /// Makes the last undone step again when it is the theme's; `false` when
    /// it isn't.
    pub(super) fn redo_theme(&mut self) -> Result<bool> {
        let d = &mut self.doc;
        if d.theme_history.redo_label(&d.history).is_none() {
            return Ok(false);
        }
        let Some(mut step) = d.theme_history.redo.pop() else {
            return Ok(false);
        };
        if step.with_edit {
            d.history
                .redo(d.package.document_mut())
                .map_err(|e| e.to_string())?;
        }
        std::mem::swap(&mut d.theme, &mut step.theme);
        d.theme_history.undo.push(step);
        d.changes.mark();
        Ok(true)
    }
}

fn both(pair: &mut RunningPair) -> (&mut Running, &mut Running) {
    (&mut pair.header, &mut pair.footer)
}

/// The stored pictures that the theme's headers and footers show, and those
/// behind the text.
pub(super) fn theme_pictures(theme: &Theme) -> impl Iterator<Item = &str> {
    let pages = || theme.master_pages.values();
    let running = pages()
        .flat_map(MasterPage::all_running)
        .flat_map(|(_, r)| r.parts())
        .filter_map(|p| match p {
            RunningPart::Picture { asset, .. } => Some(asset),
            _ => None,
        });
    let behind = pages().flat_map(MasterPage::look_pictures);
    running.chain(behind).map(AssetRef::as_str)
}

const NO_SUCH_PAGE: &str = "That master page is not in this report.";

/// Whether another Master Page than `key` has `page`'s name.
fn name_taken(theme: &Theme, key: &str, page: &MasterPage) -> bool {
    let name = page.label.to_lowercase();
    theme
        .master_pages
        .iter()
        .any(|(k, p)| k != key && p.label.trim().to_lowercase() == name)
}

/// A free key for a new Master Page called `label`: its English letters and
/// digits ("Annex A3" is `annex-a3`), or `page` when it has none.
fn free_key(theme: &Theme, label: &str) -> String {
    let words: Vec<String> = label
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    // Room for a number below the 64 letters that a key may have.
    let mut base: String = words.join("-").chars().take(56).collect();
    if base.is_empty() {
        base = "page".into();
    }
    let mut key = base.clone();
    let mut n = 2;
    while theme.master_pages.contains_key(&key) {
        key = format!("{base}-{n}");
        n += 1;
    }
    key
}

/// A refused value as a sentence for the Page setup window, without the
/// place in the file.
fn in_words(e: &ThemeError) -> String {
    let ThemeError::Invalid { at, reason } = e else {
        return e.to_string();
    };
    if at.ends_with(".label") {
        return "Give the master page a name of 1 to 200 characters.".into();
    }
    let mut letters = reason.chars();
    letters.next().map_or_else(String::new, |first| {
        format!("{}{}.", first.to_uppercase(), letters.as_str())
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn keys_come_from_the_name_and_are_free() {
        let theme = Theme::default();
        assert_eq!(free_key(&theme, "Annex  A3 (wide)"), "annex-a3-wide");
        assert_eq!(free_key(&theme, "Report Body"), "report-body-2");
        assert_eq!(free_key(&theme, "সংযুক্তি"), "page");
        let long = free_key(&theme, &"x".repeat(200));
        assert!(long.len() <= 64, "{long}");
    }

    #[test]
    fn a_refused_value_is_a_sentence() {
        let mut theme = Theme::default();
        theme.master_pages.get_mut("cover").unwrap().margins.left = 2.0;
        let e = theme.validate().unwrap_err();
        assert_eq!(in_words(&e), "Margins must be 5 to 80 mm.");
    }
}
