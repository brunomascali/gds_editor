mod action;
mod assets;
mod bottombar;
mod cell_view;
mod colors;
mod drc;
mod expanded;
mod grid;
mod labels;
mod layers;
mod leftmenu;
mod live_drc;
mod painter;
mod placement;
mod rightmenu;
mod ruler;
mod stretch;
mod toolbar;
mod units;
mod viewport;
mod visibility_toggle;
mod zoom_controls;

use std::path::PathBuf;

use gds::read_file;
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, QuitMode, Render,
    StyleRefinement, Styled, TaskExt, Window, WindowBounds, WindowOptions, application, div, px,
    rgb, size,
};

use gpui_kit::component::{h_resizable, resizable_panel};

use crate::leftmenu::LeftMenu;
use crate::leftmenu::cell_selector::CellSelector;
use crate::leftmenu::drc_panel::DrcPanel;
use crate::leftmenu::properties::Properties;
use crate::placement::PlacementPreview;
use crate::rightmenu::RightMenu;
use crate::rightmenu::layer_list::LayerList;
use crate::{bottombar::BottomBar, cell_view::CellView, toolbar::Toolbar};

const DEFAULT_PATH: &str = "testdata/stdcells.gds";

struct Root {
    toolbar: Entity<Toolbar>,
    cell_view: Entity<CellView>,
    placement_preview: Entity<PlacementPreview>,
    left_menu: Entity<LeftMenu>,
    right_menu: Entity<RightMenu>,
    bottom_bar: Entity<BottomBar>,
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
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
                                    .child(self.placement_preview.clone()),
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
    let path = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from(DEFAULT_PATH), PathBuf::from);
    let lib = read_file(&path).unwrap();

    application()
        .with_assets(assets::AppAssets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            colors::apply_theme(cx);
            let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| {
                    let library = cx.new(|_| lib);

                    let cell_view = cx.new(|cx| {
                        let mut cell_view = CellView::new(library.clone(), cx);
                        cell_view.set_path(path);
                        cell_view
                    });

                    let placement_preview =
                        cx.new(|cx| PlacementPreview::new(cell_view.clone(), cx));
                    let toolbar = cx.new(|cx| Toolbar::new(cell_view.clone(), cx));

                    let bottom_bar = cx.new(|cx| BottomBar::new(cell_view.clone(), cx));

                    let cell_selector =
                        cx.new(|cx| CellSelector::new(&library, cell_view.clone(), window, cx));
                    let properties = cx.new(|cx| Properties::new(cell_view.clone(), cx));
                    let drc_panel = cx.new(|cx| DrcPanel::new(cell_view.clone(), cx));
                    let left_menu = cx.new(|_| LeftMenu {
                        cell_view: cell_view.clone(),
                        cell_selector,
                        properties,
                        drc_panel,
                    });

                    let layer_list = cx.new(|cx| LayerList::new(cell_view.clone(), cx));
                    let right_menu = cx.new(|_| RightMenu { layer_list });
                    cx.new(|_| Root {
                        toolbar,
                        cell_view,
                        placement_preview,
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
