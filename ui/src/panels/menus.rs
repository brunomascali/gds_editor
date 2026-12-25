use gpui_kit::{
    App, Entity, IntoElement, Window,
    component::{
        Sizable, WindowExt,
        button::{Button, ButtonVariants},
        menu::DropdownMenu,
    },
    px,
};

use crate::{
    canvas::cell_view::CellView,
    files::{Open, Save, SaveAs},
    workspace::{CloseTab, NewTab},
};

pub const APP_NAME: &str = "GDS Layout Editor";
pub const APP_DESCRIPTION: &str = "View, edit and check GDSII chip layouts.";

pub fn file_menu(cell_view: &Entity<CellView>) -> impl IntoElement + use<> {
    let cell_view = cell_view.clone();
    menu_button("menu-file", "File").dropdown_menu(move |menu, _, cx| {
        menu.min_w(px(200.))
            .action_context(cell_view.read(cx).focus_handle())
            .menu("New Tab", Box::new(NewTab))
            .menu("Open...", Box::new(Open))
            .separator()
            .menu("Save", Box::new(Save))
            .menu("Save As...", Box::new(SaveAs))
            .separator()
            .menu("Close Tab", Box::new(CloseTab))
    })
}

pub fn about_button() -> impl IntoElement {
    menu_button("menu-about", "About").on_click(|_, window, cx| show_about(window, cx))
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
