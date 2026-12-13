mod action;
mod cell;
mod colors;
mod viewport;

use gds::read_file;
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, QuitMode, Render, Styled,
    TaskExt, Window, WindowBounds, WindowOptions, application, div, px, rgb, size,
};

use crate::cell::CellView;

struct Root {
    cell_view: Entity<CellView>,
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(colors::BACKGROUND))
            .child(self.cell_view.clone())
    }
}

fn main() {
    let gds = read_file("testdata/AND2_X1.gds").unwrap();
    println!("{:?}", gds);
    let extents = gds.cell_extents("AND2_X1");
    println!("{:?}", extents);

    application()
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                |_, cx| {
                    let library = cx.new(|_| gds);
                    let cell_view = cx.new(|cx| CellView::new(library, cx));
                    cx.new(|_| Root { cell_view })
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
