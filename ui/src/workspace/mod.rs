mod discard;
mod tab_bar;

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use gds::Library;
use gpui_kit::{
    AnyElement, App, AppContext, Context, Entity, EntityId, InteractiveElement, IntoElement,
    KeyBinding, ParentElement, Render, ScrollHandle, Styled, Window, actions,
    component::{WindowExt, notification::Notification, resizable::ResizableState},
    div, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    editor::Editor,
    files::{self, Open, Save, SaveAs, recent},
    start::{StartEvent, StartScreen},
    theme::{assets, colors},
    workspace::discard::confirm_discard,
};

actions!(workspace, [NewTab, CloseTab, NextTab, PreviousTab]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-t", NewTab, None),
        KeyBinding::new("ctrl-w", CloseTab, None),
        KeyBinding::new("ctrl-tab", NextTab, None),
        KeyBinding::new("ctrl-shift-tab", PreviousTab, None),
    ]);
}

enum Tab {
    Start(Entity<StartScreen>),
    Editor(Entity<Editor>),
}

impl Tab {
    fn id(&self) -> EntityId {
        match self {
            Self::Start(start) => start.entity_id(),
            Self::Editor(editor) => editor.entity_id(),
        }
    }

    fn cell_view<'a>(&self, cx: &'a App) -> Option<&'a Entity<CellView>> {
        match self {
            Self::Start(_) => None,
            Self::Editor(editor) => Some(editor.read(cx).cell_view()),
        }
    }

    fn path<'a>(&self, cx: &'a App) -> Option<&'a Path> {
        self.cell_view(cx).map(|view| view.read(cx).path())
    }

    fn is_modified(&self, cx: &App) -> bool {
        self.cell_view(cx)
            .is_some_and(|view| view.read(cx).is_modified())
    }

    fn focus(&self, window: &mut Window, cx: &mut App) {
        match self {
            Self::Start(start) => start.update(cx, |start, cx| start.focus(window, cx)),
            Self::Editor(editor) => {
                let cell_view = editor.read(cx).cell_view().clone();
                cell_view.update(cx, |view, cx| view.focus(window, cx));
            }
        }
    }

    fn element(&self) -> AnyElement {
        match self {
            Self::Start(start) => start.clone().into_any_element(),
            Self::Editor(editor) => editor.clone().into_any_element(),
        }
    }
}

pub struct Workspace {
    tabs: Vec<Tab>,
    active: usize,
    tabs_scroll: ScrollHandle,
    split: Entity<ResizableState>,
}

impl Workspace {
    pub fn new(
        files: Vec<(Library, PathBuf)>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            this.update(cx, |this, cx| this.can_quit(window, cx))
                .unwrap_or(true)
        });
        let mut this = Self {
            tabs: vec![],
            active: 0,
            tabs_scroll: ScrollHandle::new(),
            split: cx.new(|_| ResizableState::default()),
        };
        for (library, path) in files {
            this.show(library, path, window, cx);
        }
        if this.tabs.is_empty() {
            this.new_tab(window, cx);
        }
        this
    }

    fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index != self.active
            && let Some(cell_view) = self.tabs.get(self.active).and_then(|tab| tab.cell_view(cx))
        {
            cell_view.clone().update(cx, |view, cx| view.leave(cx));
        }
        self.active = index;
        if let Some(tab) = self.tabs.get(index) {
            tab.focus(window, cx);
        }
        self.tabs_scroll.scroll_to_item(index);
        cx.notify();
    }

    fn add(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tabs.push(tab);
        self.activate(self.tabs.len() - 1, window, cx);
    }

    fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = cx.new(StartScreen::new);
        cx.subscribe_in(&start, window, |this, _, event, window, cx| match event {
            StartEvent::Browse => this.browse(window, cx),
            StartEvent::Open(path) => this.open(vec![path.clone()], window, cx),
        })
        .detach();
        self.add(Tab::Start(start), window, cx);
    }

    fn step(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.activate(next_tab(self.active, self.tabs.len(), forward), window, cx);
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = self.tabs[self.active].path(cx).unwrap_or(Path::new("."));
        let this = cx.weak_entity();
        let open = move |paths, window: &mut Window, cx: &mut App| {
            let _ = this.update(cx, |this, cx| this.open(paths, window, cx));
        };
        files::choose_files(&start.to_path_buf(), Rc::new(open), window, cx);
    }

    fn open(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        let mut loading = vec![];
        for path in paths {
            if self.switch_to(&path, window, cx) {
                continue;
            }
            let library = cx.background_spawn({
                let path = path.clone();
                async move { files::read_library(&path) }
            });
            loading.push((path, library));
        }
        cx.spawn_in(window, async move |this, cx| {
            for (path, library) in loading {
                let library = library.await;
                let _ = this.update_in(cx, |this, window, cx| match library {
                    Ok(library) => this.show(library, path, window, cx),
                    Err(error) => window.push_notification(Notification::error(error), cx),
                });
            }
        })
        .detach();
    }

    fn switch_to(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let is_open = |tab: &Tab| {
            tab.path(cx)
                .is_some_and(|other| files::is_same_file(other, path))
        };
        let Some(index) = self.tabs.iter().position(is_open) else {
            return false;
        };
        self.activate(index, window, cx);
        true
    }

    fn show(
        &mut self,
        library: Library,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        recent::remember(&path);
        if self.switch_to(&path, window, cx) {
            return;
        }
        let split = self.split.clone();
        let tab = Tab::Editor(cx.new(|cx| Editor::new(library, path, split, window, cx)));
        match self.tabs.get_mut(self.active) {
            Some(start @ Tab::Start(_)) => {
                *start = tab;
                self.activate(self.active, window, cx);
            }
            _ => self.add(tab, window, cx),
        }
    }

    fn save(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(cell_view) = self.tabs[self.active].cell_view(cx).cloned() {
            files::save(&cell_view, window, cx);
        }
    }

    fn save_as(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(cell_view) = self.tabs[self.active].cell_view(cx).cloned() else {
            return;
        };
        let current = cell_view.read(cx).path().to_path_buf();
        let this = cx.weak_entity();
        let save = move |paths: Vec<PathBuf>, window: &mut Window, cx: &mut App| {
            for path in paths {
                let taken = this
                    .upgrade()
                    .is_some_and(|this| this.read(cx).is_in_another_tab(&path, &cell_view, cx));
                if taken {
                    let name = files::file_name(&path);
                    let note = format!("{name} is open in another tab. Close that tab first.");
                    window.push_notification(Notification::error(note), cx);
                } else {
                    files::save_to(&cell_view, path, window, cx);
                }
            }
        };
        files::choose_new_path(&current, Rc::new(save), window, cx);
    }

    fn is_in_another_tab(&self, path: &Path, cell_view: &Entity<CellView>, cx: &App) -> bool {
        self.tabs
            .iter()
            .filter(|tab| tab.cell_view(cx) != Some(cell_view))
            .filter_map(|tab| tab.path(cx))
            .any(|other| files::is_same_file(other, path))
    }

    fn close(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id() == id) else {
            return;
        };
        if !tab.is_modified(cx) {
            return self.remove(id, window, cx);
        }
        let name = tab.path(cx).map(files::file_name).unwrap_or_default();
        let this = cx.weak_entity();
        confirm_discard(
            format!("{name} has changes that will be lost if you close it."),
            "Discard and close",
            move |window, cx| {
                let _ = this.update(cx, |this, cx| this.remove(id, window, cx));
            },
            window,
            cx,
        );
    }

    fn remove(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id() == id) else {
            return;
        };
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            return self.new_tab(window, cx);
        }
        self.active = active_after_closing(index, self.active, self.tabs.len());
        self.activate(self.active, window, cx);
    }

    fn can_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let unsaved: Vec<String> = self
            .tabs
            .iter()
            .filter(|tab| tab.is_modified(cx))
            .filter_map(|tab| tab.path(cx).map(files::file_name))
            .collect();
        if unsaved.is_empty() {
            return true;
        }
        window.close_all_dialogs(cx);
        confirm_discard(
            quit_text(&unsaved),
            "Discard and quit",
            |window, _| window.remove_window(),
            window,
            cx,
        );
        false
    }
}

fn quit_text(unsaved: &[String]) -> String {
    let verb = if unsaved.len() == 1 { "has" } else { "have" };
    let names = unsaved.join(", ");
    format!("{names} {verb} changes that will be lost if you quit.")
}

fn next_tab(active: usize, count: usize, forward: bool) -> usize {
    let step = if forward { 1 } else { count - 1 };
    (active + step) % count
}

fn active_after_closing(closed: usize, active: usize, left: usize) -> usize {
    let shifted = if closed < active { active - 1 } else { active };
    shifted.min(left - 1)
}

impl Render for Workspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::BACKGROUND))
            .font_features(assets::equal_width_digits())
            .on_action(cx.listener(|this, _: &NewTab, window, cx| this.new_tab(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                this.close(this.tabs[this.active].id(), window, cx)
            }))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.step(true, window, cx)))
            .on_action(
                cx.listener(|this, _: &PreviousTab, window, cx| this.step(false, window, cx)),
            )
            .on_action(cx.listener(|this, _: &Open, window, cx| this.browse(window, cx)))
            .on_action(cx.listener(|this, _: &Save, window, cx| this.save(window, cx)))
            .on_action(cx.listener(|this, _: &SaveAs, window, cx| this.save_as(window, cx)))
            .children(self.tab_bar(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.tabs[self.active].element()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quitting_names_every_unsaved_file() {
        let files = ["a.gds", "b.gds"].map(String::from);
        assert_eq!(
            quit_text(&files[..1]),
            "a.gds has changes that will be lost if you quit."
        );
        assert_eq!(
            quit_text(&files),
            "a.gds, b.gds have changes that will be lost if you quit."
        );
    }

    #[test]
    fn stepping_through_tabs_wraps_around() {
        assert_eq!(next_tab(0, 3, true), 1);
        assert_eq!(next_tab(2, 3, true), 0);
        assert_eq!(next_tab(0, 3, false), 2);
        assert_eq!(next_tab(0, 1, false), 0);
    }

    #[test]
    fn closing_a_tab_keeps_the_active_one_or_moves_to_its_neighbor() {
        assert_eq!(active_after_closing(0, 2, 3), 1);
        assert_eq!(active_after_closing(3, 1, 3), 1);
        assert_eq!(active_after_closing(1, 1, 3), 1);
        assert_eq!(active_after_closing(3, 3, 3), 2);
    }
}
