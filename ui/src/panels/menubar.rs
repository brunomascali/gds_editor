use std::path::Path;

use gpui_kit::{
    App, Context, Entity, IntoElement, ParentElement, Render, Styled, Window,
    component::{
        ActiveTheme, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        menu::{DropdownMenu, PopupMenuItem},
    },
    div, px, rgb,
};

use crate::{
    canvas::cell_view::CellView,
    files::{Open, Save, SaveAs, file_name, open, save, save_as},
    theme::colors,
};

pub const HEIGHT_PX: f32 = 30.;
pub const APP_NAME: &str = "GDS Layout Editor";
pub const APP_DESCRIPTION: &str = "View, edit and check GDSII chip layouts.";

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
}
