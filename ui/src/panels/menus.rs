use std::path::Path;

use gpui_kit::{
    App, Entity, IntoElement, Window,
    component::{
        Sizable, WindowExt,
        button::{Button, ButtonVariants},
        menu::{DropdownMenu, PopupMenuItem},
    },
    px,
};

use crate::{
    canvas::cell_view::CellView,
    files::{Open, Save, SaveAs, file_name, open, save, save_as},
};

pub const APP_NAME: &str = "GDS Layout Editor";
pub const APP_DESCRIPTION: &str = "View, edit and check GDSII chip layouts.";

type FileCommand = fn(&Entity<CellView>, &mut Window, &mut App);

pub fn file_menu(cell_view: &Entity<CellView>) -> impl IntoElement + use<> {
    let cell_view = cell_view.clone();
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

pub fn about_button() -> impl IntoElement {
    menu_button("menu-about", "About").on_click(|_, window, cx| show_about(window, cx))
}

pub fn file_title(path: &Path, modified: bool) -> String {
    let edited = if modified { " (edited)" } else { "" };
    format!("{}{edited}", file_name(path))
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

fn menu_button(id: &'static str, label: &'static str) -> Button {
    Button::new(id).ghost().small().compact().label(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_title_is_the_file_name_and_marks_edits() {
        let path = Path::new("testdata/heartbeat.gds");
        assert_eq!(file_title(path, false), "heartbeat.gds");
        assert_eq!(file_title(path, true), "heartbeat.gds (edited)");
    }
}
