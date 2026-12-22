mod action;
mod bottombar;
mod cell_view;
mod colors;
mod grid;
mod layers;
mod painter;
mod rightmenu;
mod toolbar;
mod viewport;
mod zoom_controls;

use std::path::PathBuf;

use gds::read_file;
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, QuitMode, Render, Styled,
    TaskExt, Window, WindowBounds, WindowOptions, application, div, px, rgb, size,
};

use gpui_kit::component::{Theme, ThemeMode, h_resizable, resizable_panel};

use crate::rightmenu::RightMenu;
use crate::rightmenu::layer_list::LayerList;
use crate::{bottombar::BottomBar, cell_view::CellView, toolbar::Toolbar};

struct Root {
    toolbar: Entity<Toolbar>,
    cell_view: Entity<CellView>,
    right_menu: Entity<RightMenu>,
    bottom_bar: Entity<BottomBar>,
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors::BACKGROUND))
            .child(self.toolbar.clone())
            .child(
                div().flex_1().min_h_0().child(
                    h_resizable("main-split")
                        .child(
                            resizable_panel().child(
                                div()
                                    .size_full()
                                    .overflow_hidden()
                                    .child(self.cell_view.clone()),
                            ),
                        )
                        .child(
                            resizable_panel()
                                .size(px(240.))
                                .size_range(px(180.)..px(480.))
                                .child(self.right_menu.clone()),
                        ),
                ),
            )
            .child(self.bottom_bar.clone())
    }
}

fn main() {
    let path = PathBuf::from("testdata/AND2_X1.gds");
    let lib = read_file(&path).unwrap();

    application()
        .with_assets(gpui_kit::assets::Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            Theme::change(ThemeMode::Dark, None, cx);
            let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |_, cx| {
                    let library = cx.new(|_| lib);

                    let cell_view = cx.new(|cx| {
                        let mut cell_view = CellView::new(library, cx);
                        cell_view.set_path(path);
                        cell_view
                    });

                    let toolbar = cx.new(|cx| Toolbar::new(cell_view.clone(), cx));

                    let bottom_bar = cx.new(|cx| BottomBar::new(cell_view.clone(), cx));

                    let layers = cell_view.read(cx).get_cell(cx).layers();
                    let layer_list = cx.new(|cx| LayerList::new(cell_view.clone(), layers, cx));
                    let right_menu = cx.new(|_| RightMenu { layer_list });
                    cx.new(|_| Root {
                        toolbar,
                        cell_view,
                        right_menu,
                        bottom_bar,
                    })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
