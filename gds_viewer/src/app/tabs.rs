//! Tabs: the `Tab` type and opening, switching and closing tabs.

use std::path::Path;

use egui::Id;
use gdsii::gds::GDSII;

use super::{App, document::Document, paths::{canonical, display_name}};

/// One tab: an open document, or an empty tab (Ctrl+T) showing the start
/// screen. Opening a file while an empty tab is active fills that tab.
pub(super) enum Tab {
    Start { id: Id },
    Doc(Document),
}

impl Tab {
    pub(super) fn id(&self) -> Id {
        match self {
            Tab::Start { id } => *id,
            Tab::Doc(doc) => doc.id,
        }
    }

    pub(super) fn doc(&self) -> Option<&Document> {
        match self {
            Tab::Doc(doc) => Some(doc),
            Tab::Start { .. } => None,
        }
    }

    /// Text shown on the tab, and its hover text.
    pub(super) fn label(&self) -> (String, String) {
        match self {
            Tab::Start { .. } => ("New Tab".into(), "New Tab".into()),
            Tab::Doc(doc) => (display_name(Path::new(&doc.file_name)), doc.file_name.clone()),
        }
    }
}

impl App {
    /// Shows a newly opened document: in the active tab if that is an empty
    /// tab, otherwise in a new tab at the end.
    pub(super) fn add_tab(&mut self, gds: GDSII, name: String) {
        let id = self.next_tab_id();
        let mut doc = Document::new(gds, name, id);
        doc.path = canonical(Path::new(&doc.file_name));
        if self.palette.is_some() {
            doc.set_palette(self.palette.clone());
        }
        match self.tabs.get_mut(self.active) {
            Some(tab @ Tab::Start { .. }) => *tab = Tab::Doc(doc),
            _ => {
                self.tabs.push(Tab::Doc(doc));
                self.active = self.tabs.len() - 1;
            }
        }
    }

    /// Opens an empty tab with the start screen (Ctrl+T) and switches to it.
    pub(super) fn new_tab(&mut self) {
        let id = self.next_tab_id();
        self.tabs.push(Tab::Start { id });
        self.active = self.tabs.len() - 1;
    }

    /// Moves `step` tabs right (negative: left), wrapping around at the ends.
    pub(super) fn cycle_tab(&mut self, step: isize) {
        let n = self.tabs.len() as isize;
        if n > 0 {
            self.active = (self.active as isize + step).rem_euclid(n) as usize;
        }
    }

    pub(super) fn next_tab_id(&mut self) -> Id {
        let id = Id::unique(("tab", self.next_doc_id));
        self.next_doc_id += 1;
        id
    }

    /// Closes tab `index`. Removing the `Document` from `tabs` drops it, which
    /// frees the parsed GDSII, the scene geometry and the layer styles; the
    /// widget state egui kept for it is removed explicitly.
    pub(super) fn close_tab(&mut self, index: usize, ctx: &egui::Context) {
        if index >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(index);
        if let Tab::Doc(doc) = &tab {
            doc.forget_ui_state(ctx);
        }
        drop(tab);

        // Keep showing the same tab if it was after the closed one; if the
        // active tab itself was closed, show its right neighbour (or the new last).
        if index < self.active || self.active >= self.tabs.len() {
            self.active = self.active.saturating_sub(1);
        }
    }

    /// Closes every tab, freeing each document the same way `close_tab` does.
    pub(super) fn close_all_tabs(&mut self, ctx: &egui::Context) {
        while !self.tabs.is_empty() {
            self.close_tab(self.tabs.len() - 1, ctx);
        }
        self.active = 0;
    }
}
