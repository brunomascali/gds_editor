use std::path::PathBuf;

use gds::Library;
use gpui_kit::{
    App, AppContext, Context, Entity, InteractiveElement, IntoElement, ParentElement, Render,
    StyleRefinement, Styled, Window,
    component::{h_resizable, resizable_panel},
    div, px, rgb,
};

use crate::{
    canvas::{cell_view::CellView, label_editor::LabelEditor, selection_bar::SelectionBar},
    editing::placement::PlacementPreview,
    files,
    panels::{
        bottombar::BottomBar,
        leftmenu::{
            LeftMenu, cell_selector::CellSelector, drc_panel::DrcPanel, properties::Properties,
        },
        menubar::{self, MenuBar},
        rightmenu::{RightMenu, layer_list::LayerList, transistor_list::TransistorList},
        toolbar::{self, Toolbar},
    },
    theme::colors,
};

pub struct Editor {
    menu_bar: Entity<MenuBar>,
    toolbar: Entity<Toolbar>,
    cell_view: Entity<CellView>,
    placement_preview: Entity<PlacementPreview>,
    selection_bar: Entity<SelectionBar>,
    label_editor: Entity<LabelEditor>,
    left_menu: Entity<LeftMenu>,
    right_menu: Entity<RightMenu>,
    bottom_bar: Entity<BottomBar>,
}

impl Editor {
    pub fn new(
        library: Library,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let library = cx.new(|_| library);

        let cell_view = cx.new(|cx| CellView::new(library.clone(), path, cx));
        cell_view.update(cx, |view, cx| view.focus(window, cx));
        let menu_bar = cx.new(|cx| MenuBar::new(cell_view.clone(), cx));

        let placement_preview = cx.new(|cx| PlacementPreview::new(cell_view.clone(), cx));
        let selection_bar = cx.new(|cx| SelectionBar::new(cell_view.clone(), cx));
        let label_editor = cx.new(|cx| LabelEditor::new(cell_view.clone(), window, cx));
        let toolbar = cx.new(|cx| Toolbar::new(cell_view.clone(), cx));

        let bottom_bar = cx.new(|cx| BottomBar::new(cell_view.clone(), cx));

        let cell_selector = cx.new(|cx| CellSelector::new(&library, cell_view.clone(), window, cx));
        let properties = cx.new(|cx| Properties::new(cell_view.clone(), window, cx));
        let drc_panel = cx.new(|cx| DrcPanel::new(cell_view.clone(), cx));
        let left_menu =
            cx.new(|cx| LeftMenu::new(cell_view.clone(), cell_selector, properties, drc_panel, cx));

        let layer_list = cx.new(|cx| LayerList::new(cell_view.clone(), cx));
        let transistor_list = cx.new(|cx| TransistorList::new(cell_view.clone(), cx));
        let right_menu = cx.new(|_| RightMenu {
            layer_list,
            transistor_list,
        });
        Self {
            menu_bar,
            toolbar,
            cell_view,
            placement_preview,
            selection_bar,
            label_editor,
            left_menu,
            right_menu,
            bottom_bar,
        }
    }
}

impl Render for Editor {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let menu_bar_style = StyleRefinement::default()
            .w_full()
            .h(px(menubar::HEIGHT_PX))
            .flex_shrink_0();
        let command = |command: fn(&Entity<CellView>, &mut Window, &mut App)| {
            let cell_view = self.cell_view.clone();
            move |window: &mut Window, cx: &mut App| command(&cell_view, window, cx)
        };
        let (open, save, save_as) = (
            command(files::open),
            command(files::save),
            command(files::save_as),
        );

        let filled = StyleRefinement::default().size_full();
        let toolbar_style = StyleRefinement::default()
            .w_full()
            .h(px(toolbar::HEIGHT_PX))
            .flex_shrink_0();

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::BACKGROUND))
            .on_action(move |_: &files::Open, window, cx| open(window, cx))
            .on_action(move |_: &files::Save, window, cx| save(window, cx))
            .on_action(move |_: &files::SaveAs, window, cx| save_as(window, cx))
            .child(self.menu_bar.clone().cached(menu_bar_style))
            .child(self.toolbar.clone().cached(toolbar_style))
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("main-split")
                        .child(
                            resizable_panel()
                                .size(px(240.))
                                .size_range(px(140.)..px(480.))
                                .child(self.left_menu.clone().cached(filled.clone())),
                        )
                        .child(
                            resizable_panel().child(
                                div()
                                    .size_full()
                                    .relative()
                                    .overflow_hidden()
                                    .child(self.cell_view.clone().cached(filled.clone()))
                                    .child(self.placement_preview.clone())
                                    .child(self.label_editor.clone())
                                    .child(self.selection_bar.clone()),
                            ),
                        )
                        .child(
                            resizable_panel()
                                .size(px(240.))
                                .size_range(px(180.)..px(480.))
                                .child(self.right_menu.clone().cached(filled.clone())),
                        ),
                ),
            )
            .child(self.bottom_bar.clone())
    }
}
