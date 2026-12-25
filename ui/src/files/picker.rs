use std::{
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use gpui_kit::{
    App, AppContext, ClickEvent, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    Render, SharedString, StatefulInteractiveElement, Styled, Window,
    assets::IconName,
    component::{
        ActiveTheme, Disableable, Icon, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::theme::colors;

const EXTENSIONS: [&str; 3] = ["gds", "gds2", "gdsii"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Open,
    Save,
}

type OnChoose = Rc<dyn Fn(PathBuf, &mut Window, &mut App)>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Entry {
    Folder(String),
    File(String),
}

pub struct FilePicker {
    purpose: Purpose,
    folder: PathBuf,
    entries: Vec<Entry>,
    name: Entity<InputState>,
    on_choose: OnChoose,
}

pub fn show(
    purpose: Purpose,
    start: &Path,
    on_choose: impl Fn(PathBuf, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let start = std::path::absolute(start).unwrap_or_else(|_| start.to_path_buf());
    let picker = cx.new(|cx| FilePicker::new(purpose, &start, Rc::new(on_choose), window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .title(match purpose {
                Purpose::Open => "Open a GDS file",
                Purpose::Save => "Save as",
            })
            .w(px(560.))
            .child(picker.clone())
    });
}

impl FilePicker {
    fn new(
        purpose: Purpose,
        start: &Path,
        on_choose: OnChoose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = start.file_name().unwrap_or_default().to_string_lossy();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name.into_owned()));
        cx.subscribe_in(&input, window, |this, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => this.confirm(window, cx),
            InputEvent::Change => cx.notify(),
            _ => {}
        })
        .detach();
        let folder = match start.parent() {
            Some(parent) if !start.is_dir() => parent.to_path_buf(),
            _ => start.to_path_buf(),
        };
        Self {
            purpose,
            entries: entries(&folder),
            folder,
            name: input,
            on_choose,
        }
    }

    fn enter(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.entries = entries(&folder);
        self.folder = folder;
        cx.notify();
    }

    fn target(&self, cx: &App) -> Option<PathBuf> {
        let name = self.name.read(cx).value();
        (!name.trim().is_empty()).then(|| self.folder.join(name.trim()))
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(path) = self.target(cx) {
            self.choose(path, window, cx);
        }
    }

    fn choose(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if path.is_dir() {
            return self.enter(path, cx);
        }
        let on_choose = self.on_choose.clone();
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| on_choose(path, window, cx));
    }

    fn click(&mut self, entry: &Entry, window: &mut Window, cx: &mut Context<Self>) {
        match (entry, self.purpose) {
            (Entry::Folder(name), _) => self.enter(self.folder.join(name), cx),
            (Entry::File(name), Purpose::Open) => {
                self.choose(self.folder.join(name), window, cx);
            }
            (Entry::File(name), Purpose::Save) => {
                let name = name.clone();
                self.name
                    .update(cx, |input, cx| input.set_value(name, window, cx));
                cx.notify();
            }
        }
    }

    fn row(&self, index: usize, entry: &Entry, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (icon, name) = match entry {
            Entry::Folder(name) => (IconName::Folder, name),
            Entry::File(name) => (IconName::File, name),
        };
        let clicked = entry.clone();
        div()
            .id(("file", index))
            .h(px(28.))
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|row| row.bg(cx.theme().secondary_hover))
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.click(&clicked, window, cx)
                }),
            )
            .child(
                Icon::new(icon)
                    .small()
                    .text_color(cx.theme().muted_foreground),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(name.clone())),
            )
    }

    fn save_row(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let target = self.target(cx);
        let replaces = target.as_ref().is_some_and(|path| path.is_file());
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(div().flex_1().min_w_0().child(Input::new(&self.name)))
            .child(
                Button::new("save-file")
                    .primary()
                    .label(if replaces { "Replace" } else { "Save" })
                    .disabled(target.is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx))),
            )
    }
}

impl Render for FilePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let parent = self.folder.parent().map(Path::to_path_buf);
        let rows: Vec<_> = self
            .entries
            .iter()
            .enumerate()
            .map(|(index, entry)| self.row(index, entry, cx))
            .collect();
        let is_empty = rows.is_empty();

        div()
            .flex()
            .flex_col()
            .gap_3()
            .text_size(px(13.))
            .text_color(rgb(colors::SELECTION))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("parent-folder")
                            .ghost()
                            .small()
                            .icon(IconName::ArrowUp)
                            .tooltip("Parent folder")
                            .disabled(parent.is_none())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if let Some(parent) = parent.clone() {
                                    this.enter(parent, cx);
                                }
                            })),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_color(cx.theme().muted_foreground)
                            .child(self.folder.display().to_string()),
                    ),
            )
            .child(
                div()
                    .id("files")
                    .h(px(300.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(rows)
                    .when(is_empty, |list| {
                        list.child(
                            div()
                                .p_2()
                                .text_color(cx.theme().muted_foreground)
                                .child("No folders or GDS files here"),
                        )
                    }),
            )
            .when(self.purpose == Purpose::Save, |picker| {
                picker.child(self.save_row(cx))
            })
    }
}

fn entries(folder: &Path) -> Vec<Entry> {
    let Ok(found) = fs::read_dir(folder) else {
        return vec![];
    };
    let mut entries: Vec<Entry> = found
        .flatten()
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            if name.starts_with('.') {
                None
            } else if path.is_dir() {
                Some(Entry::Folder(name))
            } else {
                is_layout(&path).then_some(Entry::File(name))
            }
        })
        .collect();
    entries.sort();
    entries
}

fn is_layout(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        EXTENSIONS
            .iter()
            .any(|known| extension.eq_ignore_ascii_case(known))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_come_first_and_other_files_are_left_out() {
        let folder = std::env::temp_dir().join(format!("gds-picker-{}", std::process::id()));
        fs::create_dir_all(folder.join("cells")).unwrap();
        fs::create_dir_all(folder.join(".hidden")).unwrap();
        for name in ["b.gds", "a.GDS", "notes.txt"] {
            fs::write(folder.join(name), "").unwrap();
        }
        let found = entries(&folder);
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!(
            found,
            [
                Entry::Folder("cells".into()),
                Entry::File("a.GDS".into()),
                Entry::File("b.gds".into())
            ]
        );
    }
}
