mod canvas;
mod drc;
mod editing;
mod editor;
mod files;
mod panels;
mod rendering;
mod start;
mod theme;
mod units;
mod workspace;

use std::path::PathBuf;

use gpui_kit::{
    App, AppContext, Bounds, QuitMode, TaskExt, WindowBounds, WindowOptions, application, px, size,
};

use crate::{
    rendering::gpu,
    theme::{assets, colors},
    workspace::Workspace,
};

fn setup(cx: &mut App) {
    assets::load_fonts(cx);
    colors::apply_theme(cx);
    files::bind_keys(cx);
    workspace::bind_keys(cx);
}

fn main() {
    gpu::prefer_hardware_on_wsl();
    let files: Result<Vec<_>, _> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .map(|path| files::read_library(&path).map(|library| (library, path)))
        .collect();
    let files = match files {
        Ok(files) => files,
        Err(error) => return eprintln!("{error}"),
    };

    application()
        .with_assets(assets::AppAssets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(|cx: &mut App| {
            gpui_kit::init(cx);
            setup(cx);
            let bounds = Bounds::centered(None, size(px(1280.0), px(720.0)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                cx,
                |window, cx| cx.new(|cx| Workspace::new(files, window, cx)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
