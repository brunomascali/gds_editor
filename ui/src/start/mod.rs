mod backdrop;

use std::path::{Path, PathBuf};

use gpui_kit::{
    ClickEvent, Context, Div, FocusHandle, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Window,
    assets::IconName,
    component::{
        ActiveTheme, Sizable,
        button::{Button, ButtonVariants},
        tooltip::Tooltip,
    },
    div,
    prelude::FluentBuilder,
    px, rgb,
};

use crate::{
    files::{self, OnOpen, recent},
    panels::menubar,
    start::backdrop::Backdrop,
    theme::colors,
};

const WIDTH_PX: f32 = 560.;
const ROW_HEIGHT_PX: f32 = 34.;
const NAME_WIDTH_PX: f32 = 190.;
const SHOWN: usize = 5;
const EXAMPLES_FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/testdata");
const EXAMPLES: [(&str, &str); 3] = [
    ("AND2_X1.gds", "One AND gate"),
    ("stdcells.gds", "A library of 135 cells"),
    ("heartbeat.gds", "A small chip"),
];

struct Row {
    path: PathBuf,
    detail: String,
    age: Option<String>,
}

pub struct StartScreen {
    title: &'static str,
    rows: Vec<Row>,
    backdrop: Option<Backdrop>,
    on_open: OnOpen,
    focus_handle: FocusHandle,
}

impl StartScreen {
    pub fn new(on_open: OnOpen, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);
        let recent = recent_rows();
        let (title, rows) = if recent.is_empty() {
            ("Examples", example_rows())
        } else {
            ("Recent", recent)
        };
        Self {
            title,
            rows,
            backdrop: Backdrop::load(),
            on_open,
            focus_handle,
        }
    }

    fn choose_file(&self, window: &mut Window, cx: &mut Context<Self>) {
        files::choose_file(Path::new("."), self.on_open.clone(), window, cx);
    }

    fn row(&self, index: usize, row: &Row, cx: &Context<Self>) -> impl IntoElement + use<> {
        let muted = cx.theme().muted_foreground;
        let path = row.path.clone();
        let full_path: SharedString = path.display().to_string().into();
        div()
            .id(("start-file", index))
            .h(px(ROW_HEIGHT_PX))
            .px_3()
            .flex()
            .items_center()
            .gap_3()
            .rounded(px(4.))
            .cursor_pointer()
            .hover(|row| row.bg(rgb(colors::ROW_HOVER)))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                files::open_path(path.clone(), this.on_open.clone(), window, cx);
            }))
            .tooltip(move |window, cx| Tooltip::new(full_path.clone()).build(window, cx))
            .child(
                div()
                    .w(px(NAME_WIDTH_PX))
                    .flex_shrink_0()
                    .truncate()
                    .child(files::file_name(&row.path)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis_start()
                    .text_color(muted)
                    .child(row.detail.clone()),
            )
            .children(
                row.age
                    .clone()
                    .map(|age| div().flex_shrink_0().text_color(muted).child(age)),
            )
    }

    fn files(&self, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .px_3()
                    .pb_2()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(self.title),
            )
            .children(
                self.rows
                    .iter()
                    .enumerate()
                    .map(|(index, row)| self.row(index, row, cx)),
            )
    }
}

fn recent_rows() -> Vec<Row> {
    let now = recent::now();
    recent::existing(SHOWN)
        .into_iter()
        .map(|file| Row {
            detail: recent::folder_text(&file.path),
            age: Some(recent::age_text(now.saturating_sub(file.used_at))),
            path: file.path,
        })
        .collect()
}

fn example_rows() -> Vec<Row> {
    EXAMPLES
        .into_iter()
        .map(|(name, detail)| Row {
            path: Path::new(EXAMPLES_FOLDER).join(name),
            detail: detail.into(),
            age: None,
        })
        .filter(|row| row.path.is_file())
        .collect()
}

impl Render for StartScreen {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        div()
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|this, _: &files::Open, window, cx| this.choose_file(window, cx)),
            )
            .size_full()
            .relative()
            .overflow_hidden()
            .p_4()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(13.))
            .text_color(rgb(colors::SELECTION))
            .children(self.backdrop.as_ref().map(Backdrop::element))
            .child(
                div()
                    .relative()
                    .w(px(WIDTH_PX))
                    .max_w_full()
                    .flex()
                    .flex_col()
                    .gap(px(32.))
                    .child(
                        div()
                            .px_3()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .text_size(px(30.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(menubar::APP_NAME),
                            )
                            .child(
                                div()
                                    .text_size(px(14.))
                                    .text_color(muted)
                                    .child(menubar::APP_DESCRIPTION),
                            ),
                    )
                    .child(
                        div()
                            .px_3()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                Button::new("open-gds")
                                    .primary()
                                    .large()
                                    .cursor_pointer()
                                    .icon(IconName::FolderOpen)
                                    .label("Open GDS")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.choose_file(window, cx)
                                    })),
                            )
                            .child(div().text_color(muted).child("Ctrl+O")),
                    )
                    .when(!self.rows.is_empty(), |content| {
                        content.child(self.files(cx))
                    }),
            )
    }
}
