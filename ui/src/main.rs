mod action;
mod assets;
mod bottombar;
mod cell_view;
mod colors;
mod coverage;
mod drc;
mod expanded;
mod filepicker;
mod gpu;
mod grid;
mod label_editor;
mod labels;
mod layers;
mod leftmenu;
mod live_drc;
mod menubar;
mod painter;
mod placement;
mod raster;
mod rightmenu;
mod ruler;
mod selection_bar;
mod stretch;
mod toolbar;
mod units;
mod viewport;
mod visibility_toggle;
mod zoom_controls;

use std::path::PathBuf;

use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, ParentElement,
    QuitMode, Render, StyleRefinement, Styled, TaskExt, Window, WindowBounds, WindowOptions,
    application, div, px, rgb, size,
};

use gpui_kit::component::{h_resizable, resizable_panel};

use crate::label_editor::LabelEditor;
use crate::leftmenu::LeftMenu;
use crate::leftmenu::cell_selector::CellSelector;
use crate::leftmenu::drc_panel::DrcPanel;
use crate::leftmenu::properties::Properties;
use crate::menubar::MenuBar;
use crate::placement::PlacementPreview;
use crate::rightmenu::RightMenu;
use crate::rightmenu::layer_list::LayerList;
use crate::rightmenu::transistor_list::TransistorList;
use crate::selection_bar::SelectionBar;
use crate::{bottombar::BottomBar, cell_view::CellView, toolbar::Toolbar};

const DEFAULT_PATH: &str = "testdata/stdcells.gds";

struct Root {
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

impl Render for Root {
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
            command(menubar::open),
            command(menubar::save),
            command(menubar::save_as),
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
            .on_action(move |_: &menubar::Open, window, cx| open(window, cx))
            .on_action(move |_: &menubar::Save, window, cx| save(window, cx))
            .on_action(move |_: &menubar::SaveAs, window, cx| save_as(window, cx))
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

fn main() {
    gpu::prefer_hardware_on_wsl();
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from(DEFAULT_PATH), PathBuf::from);
    let lib = match menubar::read_library(&path) {
        Ok(lib) => lib,
        Err(error) => return eprintln!("{error}"),
    };

    application()
        .with_assets(assets::AppAssets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            colors::apply_theme(cx);
            menubar::bind_keys(cx);
            let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let library = cx.new(|_| lib);

                    let cell_view = cx.new(|cx| CellView::new(library.clone(), path, cx));
                    cell_view.update(cx, |view, cx| view.focus(window, cx));
                    let menu_bar = cx.new(|cx| MenuBar::new(cell_view.clone(), cx));

                    let placement_preview =
                        cx.new(|cx| PlacementPreview::new(cell_view.clone(), cx));
                    let selection_bar = cx.new(|cx| SelectionBar::new(cell_view.clone(), cx));
                    let label_editor = cx.new(|cx| LabelEditor::new(cell_view.clone(), window, cx));
                    let toolbar = cx.new(|cx| Toolbar::new(cell_view.clone(), cx));

                    let bottom_bar = cx.new(|cx| BottomBar::new(cell_view.clone(), cx));

                    let cell_selector =
                        cx.new(|cx| CellSelector::new(&library, cell_view.clone(), window, cx));
                    let properties = cx.new(|cx| Properties::new(cell_view.clone(), window, cx));
                    let drc_panel = cx.new(|cx| DrcPanel::new(cell_view.clone(), cx));
                    let left_menu = cx.new(|cx| {
                        LeftMenu::new(cell_view.clone(), cell_selector, properties, drc_panel, cx)
                    });

                    let layer_list = cx.new(|cx| LayerList::new(cell_view.clone(), cx));
                    let transistor_list = cx.new(|cx| TransistorList::new(cell_view.clone(), cx));
                    let right_menu = cx.new(|_| RightMenu {
                        layer_list,
                        transistor_list,
                    });
                    cx.new(|_| Root {
                        menu_bar,
                        toolbar,
                        cell_view,
                        placement_preview,
                        selection_bar,
                        label_editor,
                        left_menu,
                        right_menu,
                        bottom_bar,
                    })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
