use gpui_kit::Context;

use crate::{
    canvas::cell_view::CellView,
    editing::{
        action::{Action, HistoryEntry},
        ruler::Ruler,
    },
};

impl CellView {
    pub(super) fn record(&mut self, action: Action) {
        self.modified = true;
        self.history.push(HistoryEntry::Edit {
            cell: self.current_cell.clone(),
            action,
        });
        self.undone.clear();
    }

    pub(super) fn change_rulers(&mut self, rulers: Vec<Ruler>) {
        let previous = std::mem::replace(&mut self.rulers, rulers);
        self.history.push(HistoryEntry::Rulers(previous));
        self.undone.clear();
    }

    pub fn can_undo(&self) -> bool {
        self.ruler_anchor.is_some()
            || self.carried.is_some()
            || self
                .history
                .last()
                .is_some_and(|entry| !self.blocks_undo(entry))
    }

    pub fn can_redo(&self) -> bool {
        !self.is_placing()
            && self
                .undone
                .last()
                .is_some_and(|entry| !self.blocks_undo(entry))
    }

    fn blocks_undo(&self, entry: &HistoryEntry) -> bool {
        self.is_locked() && matches!(entry, HistoryEntry::Edit { .. })
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.cancel_label(cx) {
            return;
        }
        if self.cancel_edge_drag().is_some()
            || self.cancel_area_drag()
            || self.carried.take().is_some()
            || self.ruler_anchor.take().is_some()
        {
            cx.notify();
            return;
        }
        if self.can_undo()
            && let Some(entry) = self.history.pop()
        {
            let reverse = self.apply(cx, entry);
            self.undone.extend(reverse);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.label_edit.is_none()
            && self.can_redo()
            && let Some(entry) = self.undone.pop()
        {
            let reverse = self.apply(cx, entry);
            self.history.extend(reverse);
        }
    }

    fn apply(&mut self, cx: &mut Context<Self>, entry: HistoryEntry) -> Option<HistoryEntry> {
        cx.notify();
        let (cell, action) = match entry {
            HistoryEntry::Rulers(rulers) => {
                let previous = std::mem::replace(&mut self.rulers, rulers);
                return Some(HistoryEntry::Rulers(previous));
            }
            HistoryEntry::Edit { cell, action } => (cell, action),
        };
        self.set_current_cell(&cell, cx);
        self.selected.clear();
        self.hovered = None;
        self.move_anchor = None;
        self.modified = true;
        let action = self.library.update(cx, |library, cx| {
            let cell = library.cell_mut(&cell)?;
            cx.notify();
            Some(action.apply(cell))
        })?;
        Some(HistoryEntry::Edit { cell, action })
    }
}
