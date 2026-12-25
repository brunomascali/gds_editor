mod action;
mod assets;
mod bottombar;
mod cell_view;
mod colors;
mod coverage;
mod drc;
mod editor;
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

use std::{
    path::{Path, PathBuf},
    rc::Rc,
};

use gds::Library;
use gpui_kit::{
    App, AppContext, Bounds, Context, Entity, FocusHandle, InteractiveElement, IntoElement,
    ParentElement, QuitMode, Render, Styled, TaskExt, Window, WindowBounds, WindowOptions,
    application,
    assets::IconName,
    component::{
        Sizable,
        button::{Button, ButtonVariants},
    },
    div,
    prelude::FluentBuilder,
    px, rgb, size,
};

use crate::editor::Editor;

struct Root {
    editor: Option<Entity<Editor>>,
    focus_handle: FocusHandle,
}

impl Root {
    fn new(file: Option<(Library, PathBuf)>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let mut root = Self {
            editor: None,
            focus_handle,
        };
        if let Some((library, path)) = file {
            root.show(library, path, window, cx);
        }
        root
    }

    fn show(
        &mut self,
        library: Library,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor = Some(cx.new(|cx| Editor::new(library, path, window, cx)));
        cx.notify();
    }

    fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let root = cx.entity();
        let show = move |library, path, window: &mut Window, cx: &mut App| {
            root.update(cx, |root, cx| root.show(library, path, window, cx));
        };
        menubar::choose_file(Path::new("."), Rc::new(show), window, cx);
    }
}

impl Render for Root {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(rgb(colors::BACKGROUND))
            .map(|root| match &self.editor {
                Some(editor) => root.child(editor.clone()),
                None => root
                    .track_focus(&self.focus_handle)
                    .on_action(
                        cx.listener(|this, _: &menubar::Open, window, cx| this.open(window, cx)),
                    )
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        Button::new("open-gds")
                            .primary()
                            .large()
                            .cursor_pointer()
                            .icon(IconName::FolderOpen)
                            .label("Open GDS")
                            .tooltip("Choose a layout to open (Ctrl+O)")
                            .on_click(cx.listener(|this, _, window, cx| this.open(window, cx))),
                    ),
            })
    }
}

fn main() {
    gpu::prefer_hardware_on_wsl();
    let file = match std::env::args_os().nth(1).map(PathBuf::from) {
        Some(path) => match menubar::read_library(&path) {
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
            colors::apply_theme(cx);
            menubar::bind_keys(cx);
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
