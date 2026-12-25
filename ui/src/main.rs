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

use std::{path::PathBuf, rc::Rc};

use gds::Library;
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, IntoElement, ParentElement, QuitMode, Render, Styled,
    TaskExt, Window, WindowBounds, WindowOptions, application, div, prelude::FluentBuilder, px,
    rgb, size,
};

use crate::{
    editor::Editor,
    files::recent,
    rendering::gpu,
    start::StartScreen,
    theme::{assets, colors},
};

enum Root {
    Start(Entity<StartScreen>),
    Editor(Entity<Editor>),
}

impl Root {
    fn new(file: Option<(Library, PathBuf)>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        if let Some((library, path)) = file {
            return Self::editor(library, path, window, cx);
        }
        let root = cx.weak_entity();
        let show = move |library, path, window: &mut Window, cx: &mut App| {
            let _ = root.update(cx, |root, cx| {
                if matches!(root, Self::Start(_)) {
                    *root = Self::editor(library, path, window, cx);
                    cx.notify();
                }
            });
        };
        Self::Start(cx.new(|cx| StartScreen::new(Rc::new(show), window, cx)))
    }

    fn editor(
        library: Library,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        recent::remember(&path);
        Self::Editor(cx.new(|cx| Editor::new(library, path, window, cx)))
    }
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(colors::BACKGROUND))
            .font_features(assets::equal_width_digits())
            .map(|root| match self {
                Self::Start(start) => root.child(start.clone()),
                Self::Editor(editor) => root.child(editor.clone()),
            })
    }
}

fn setup(cx: &mut App) {
    assets::load_fonts(cx);
    colors::apply_theme(cx);
    files::bind_keys(cx);
}

fn main() {
    gpu::prefer_hardware_on_wsl();
    let file = match std::env::args_os().nth(1).map(PathBuf::from) {
        Some(path) => match files::read_library(&path) {
            Ok(library) => Some((library, path)),
            Err(error) => return eprintln!("{error}"),
        },
        None => None,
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
                |window, cx| cx.new(|cx| Root::new(file, window, cx)),
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
