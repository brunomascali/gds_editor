use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use gpui_kit::{
    App, AppContext, AsyncWindowContext, Context, Entity, IntoElement, KeyBinding, ParentElement,
    PathPromptOptions, Render, Result, Styled, Window, actions,
    component::{
        ActiveTheme, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        menu::{DropdownMenu, PopupMenuItem},
        notification::Notification,
    },
    div, px, rgb,
};

use crate::{
    cell_view::CellView,
    colors,
    filepicker::{self, Purpose},
    recent,
};

pub const HEIGHT_PX: f32 = 30.;
pub const APP_NAME: &str = "GDS Layout Editor";
pub const APP_DESCRIPTION: &str = "View, edit and check GDSII chip layouts.";

actions!(file, [Open, Save, SaveAs]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-o", Open, None),
        KeyBinding::new("ctrl-s", Save, None),
        KeyBinding::new("ctrl-shift-s", SaveAs, None),
    ]);
}

pub fn open(cell_view: &Entity<CellView>, window: &mut Window, cx: &mut App) {
    if !cell_view.read(cx).is_modified() {
        return replace_file(cell_view, window, cx);
    }
    let name = file_name(cell_view.read(cx).path());
    let cell_view = cell_view.clone();
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let cell_view = cell_view.clone();
        dialog
            .title("Discard unsaved changes?")
            .description(format!(
                "{name} has changes that will be lost if you open another file."
            ))
            .show_cancel(true)
            .ok_text("Discard and open")
            .on_ok(move |_, window, cx| {
                replace_file(&cell_view, window, cx);
                true
            })
    });
}

fn replace_file(cell_view: &Entity<CellView>, window: &mut Window, cx: &mut App) {
    let start = cell_view.read(cx).path().to_path_buf();
    let cell_view = cell_view.clone();
    let show = move |library, path: PathBuf, _: &mut Window, cx: &mut App| {
        recent::remember(&path);
        cell_view.update(cx, |view, cx| view.open(library, path, cx));
    };
    choose_file(&start, Rc::new(show), window, cx);
}

pub type OnOpen = Rc<dyn Fn(gds::Library, PathBuf, &mut Window, &mut App)>;

pub fn choose_file(start: &Path, on_open: OnOpen, window: &mut Window, cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: None,
    });
    let start = start.to_path_buf();
    window
        .spawn(cx, async move |cx| {
            let path = match chosen.await {
                Ok(Ok(Some(paths))) => paths.into_iter().next(),
                Ok(Err(_)) => {
                    let _ = cx.update(|window, cx| pick_file(&start, on_open, window, cx));
                    return;
                }
                _ => None,
            };
            if let Some(path) = path {
                load(on_open, path, cx).await;
            }
        })
        .detach();
}

fn pick_file(start: &Path, on_open: OnOpen, window: &mut Window, cx: &mut App) {
    let open = move |path, window: &mut Window, cx: &mut App| {
        open_path(path, on_open.clone(), window, cx);
    };
    filepicker::show(Purpose::Open, start, open, window, cx);
}

pub fn open_path(path: PathBuf, on_open: OnOpen, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| load(on_open, path, cx).await)
        .detach();
}

async fn load(on_open: OnOpen, path: PathBuf, cx: &mut AsyncWindowContext) {
    let library = cx
        .background_spawn({
            let path = path.clone();
            async move { read_library(&path) }
        })
        .await;
    match library {
        Ok(library) => {
            let _ = cx.update(|window, cx| on_open(library, path, window, cx));
        }
        Err(error) => show_error(cx, error),
    }
}

pub fn read_library(path: &Path) -> Result<gds::Library, String> {
    match gds::read_file(path) {
        Ok(library) if library.cells.is_empty() => Err(format!("{} has no cells", path.display())),
        Ok(library) => Ok(library),
        Err(error) => Err(format!("Could not open {}: {error}", path.display())),
    }
}

pub fn save(cell_view: &Entity<CellView>, window: &mut Window, cx: &mut App) {
    let path = cell_view.read(cx).path().to_path_buf();
    write(cell_view, path, window, cx);
}

pub fn save_as(cell_view: &Entity<CellView>, window: &mut Window, cx: &mut App) {
    let path = cell_view.read(cx).path();
    let directory = std::path::absolute(path)
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .unwrap_or_default();
    let chosen = cx.prompt_for_new_path(&directory, Some(&file_name(path)));
    let cell_view = cell_view.clone();
    window
        .spawn(cx, async move |cx| match chosen.await {
            Ok(Ok(Some(path))) => {
                let _ = cx.update(|window, cx| write(&cell_view, path, window, cx));
            }
            Ok(Err(_)) => {
                let _ = cx.update(|window, cx| {
                    let start = cell_view.read(cx).path().to_path_buf();
                    let save = move |path, window: &mut Window, cx: &mut App| {
                        write(&cell_view, path, window, cx)
                    };
                    filepicker::show(Purpose::Save, &start, save, window, cx);
                });
            }
            _ => {}
        })
        .detach();
}

fn write(cell_view: &Entity<CellView>, path: PathBuf, window: &mut Window, cx: &mut App) {
    let name = file_name(&path);
    let note = match cell_view.update(cx, |view, cx| view.save_to(path.clone(), cx)) {
        Ok(()) => {
            recent::remember(&path);
            Notification::success(format!("Saved {name}"))
        }
        Err(error) => Notification::error(format!("Could not save {name}: {error}")),
    };
    window.push_notification(note, cx);
}

fn show_error(cx: &mut AsyncWindowContext, message: String) {
    let _ = cx.update(|window, cx| window.push_notification(Notification::error(message), cx));
}

fn show_about(window: &mut Window, cx: &mut App) {
    window.open_alert_dialog(cx, |dialog, _, _| {
        dialog
            .title(APP_NAME)
            .description(format!(
                "Version {}. {APP_DESCRIPTION}",
                env!("CARGO_PKG_VERSION")
            ))
            .ok_text("Close")
    });
}

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn title(path: &Path, modified: bool) -> String {
    let edited = if modified { " (edited)" } else { "" };
    format!("{}{edited}", file_name(path))
}

type FileCommand = fn(&Entity<CellView>, &mut Window, &mut App);

pub struct MenuBar {
    cell_view: Entity<CellView>,
}

impl MenuBar {
    pub fn new(cell_view: Entity<CellView>, cx: &mut Context<Self>) -> Self {
        cx.observe(&cell_view, |_, _, cx| cx.notify()).detach();
        Self { cell_view }
    }

    fn file_menu(&self) -> impl IntoElement + use<> {
        let cell_view = self.cell_view.clone();
        let item = move |label: &'static str, command: FileCommand| {
            let cell_view = cell_view.clone();
            PopupMenuItem::new(label).on_click(move |_, window, cx| command(&cell_view, window, cx))
        };
        menu_button("menu-file", "File").dropdown_menu(move |menu, _, _| {
            menu.min_w(px(200.))
                .item(item("Open...", open).action(Box::new(Open)))
                .separator()
                .item(item("Save", save).action(Box::new(Save)))
                .item(item("Save As...", save_as).action(Box::new(SaveAs)))
        })
    }
}

fn menu_button(id: &'static str, label: &'static str) -> Button {
    Button::new(id).ghost().small().label(label)
}

impl Render for MenuBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cell_view = self.cell_view.read(cx);
        let title = title(cell_view.path(), cell_view.is_modified());

        div()
            .bg(rgb(colors::TOOLBAR))
            .border_b_1()
            .border_color(cx.theme().title_bar_border)
            .size_full()
            .flex()
            .items_center()
            .px(px(8.))
            .gap(px(2.))
            .child(self.file_menu())
            .child(
                menu_button("menu-about", "About").on_click(|_, window, cx| show_about(window, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_size(px(12.))
                    .text_color(cx.theme().muted_foreground)
                    .child(title),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_is_the_file_name_and_marks_edits() {
        let path = Path::new("testdata/heartbeat.gds");
        assert_eq!(title(path, false), "heartbeat.gds");
        assert_eq!(title(path, true), "heartbeat.gds (edited)");
    }

    #[test]
    fn a_missing_file_gives_a_readable_error() {
        let error = read_library(Path::new("does-not-exist.gds")).unwrap_err();
        assert!(error.starts_with("Could not open does-not-exist.gds"));
    }
}
