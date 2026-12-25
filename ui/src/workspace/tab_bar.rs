use std::path::Path;

use gpui_kit::{
    ClickEvent, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled,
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
    files,
    theme::colors,
    workspace::{Tab, Workspace},
};

const HEIGHT_PX: f32 = 34.;
const MIN_WIDTH_PX: f32 = 120.;
const MAX_WIDTH_PX: f32 = 240.;
const MARK_PX: f32 = 18.;
const DOT_PX: f32 = 7.;
const GROUP: &str = "tab";

impl Workspace {
    pub(super) fn tab_bar(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        if matches!(self.tabs[..], [Tab::Start(_)]) {
            return None;
        }
        let paths: Vec<Option<&Path>> = self.tabs.iter().map(|tab| tab.path(cx)).collect();
        let tabs: Vec<_> = self
            .tabs
            .iter()
            .enumerate()
            .map(|(index, tab)| self.tab(index, tab, folder_shown(&paths, index), cx))
            .collect();
        let bar = div()
            .flex_shrink_0()
            .w_full()
            .h(px(HEIGHT_PX))
            .flex()
            .text_size(px(13.))
            .child(
                div()
                    .id("tabs")
                    .h_full()
                    .min_w_0()
                    .flex()
                    .overflow_x_scroll()
                    .track_scroll(&self.tabs_scroll)
                    .children(tabs),
            )
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .px_1()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(rgb(colors::BORDER))
                    .child(
                        Button::new("new-tab")
                            .ghost()
                            .small()
                            .compact()
                            .icon(IconName::Plus)
                            .accessibility_label("New tab")
                            .tooltip("New tab (Ctrl+T)")
                            .on_click(cx.listener(|this, _, window, cx| this.new_tab(window, cx))),
                    ),
            );
        Some(bar)
    }

    fn tab(
        &self,
        index: usize,
        tab: &Tab,
        folder: Option<String>,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = tab.id();
        let active = index == self.active;
        let modified = tab.is_modified(cx);
        let muted = cx.theme().muted_foreground;
        let name = tab.path(cx).map_or("New tab".into(), files::file_name);
        let tooltip = tab.path(cx).map(|path| tooltip_text(path, modified));

        div()
            .id(("tab", id))
            .group(GROUP)
            .h_full()
            .min_w(px(MIN_WIDTH_PX))
            .max_w(px(MAX_WIDTH_PX))
            .pl_3()
            .pr_2()
            .flex()
            .items_center()
            .gap_2()
            .cursor_pointer()
            .border_r_1()
            .border_color(rgb(colors::BORDER))
            .text_color(muted)
            .when(!active, |tab| {
                tab.border_b_1().hover(|tab| tab.bg(rgb(colors::ROW_HOVER)))
            })
            .when(active, |tab| {
                tab.bg(rgb(colors::TOOLBAR))
                    .text_color(rgb(colors::SELECTION))
            })
            .on_click(
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.activate(index, window, cx)
                }),
            )
            .on_aux_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.is_middle_click() {
                    this.close(id, window, cx);
                }
            }))
            .when_some(tooltip, |tab, text| {
                tab.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
            })
            .child(div().flex_1().min_w_0().truncate().child(name))
            .children(folder.map(|folder| {
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(muted)
                    .child(folder)
            }))
            .child(self.close_mark(tab, active, modified, cx))
    }

    fn close_mark(
        &self,
        tab: &Tab,
        active: bool,
        modified: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = tab.id();
        div()
            .relative()
            .flex_shrink_0()
            .size(px(MARK_PX))
            .when(modified, |mark| {
                mark.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .group_hover(GROUP, |dot| dot.invisible())
                        .child(
                            div()
                                .size(px(DOT_PX))
                                .rounded_full()
                                .bg(rgb(colors::SELECTION)),
                        ),
                )
            })
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .when(modified || !active, |close| {
                        close
                            .invisible()
                            .group_hover(GROUP, |close| close.visible())
                    })
                    .child(
                        Button::new(("close-tab", id))
                            .ghost()
                            .xsmall()
                            .compact()
                            .size(px(MARK_PX))
                            .icon(IconName::X)
                            .accessibility_label("Close tab")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.close(id, window, cx);
                            })),
                    ),
            )
    }
}

fn tooltip_text(path: &Path, modified: bool) -> SharedString {
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let unsaved = if modified { " (unsaved changes)" } else { "" };
    format!("{}{unsaved}", path.display()).into()
}

fn folder_shown(paths: &[Option<&Path>], index: usize) -> Option<String> {
    let path = paths[index]?;
    let same_name = |other: &&Path| other.file_name() == path.file_name();
    if paths
        .iter()
        .flatten()
        .filter(|other| same_name(other))
        .count()
        < 2
    {
        return None;
    }
    let path = std::path::absolute(path).ok()?;
    Some(files::file_name(path.parent()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_folder_is_shown_only_for_files_with_the_same_name() {
        let paths = ["/old/top.gds", "/new/top.gds", "/new/cell.gds"].map(|p| Some(Path::new(p)));
        assert_eq!(folder_shown(&paths, 0), Some("old".into()));
        assert_eq!(folder_shown(&paths, 1), Some("new".into()));
        assert_eq!(folder_shown(&paths, 2), None);
        assert_eq!(folder_shown(&[None, None], 0), None);
    }

    #[test]
    fn the_tooltip_has_the_full_path_and_marks_edits() {
        let path = Path::new("/chips/top.gds");
        assert_eq!(tooltip_text(path, false), "/chips/top.gds");
        assert_eq!(tooltip_text(path, true), "/chips/top.gds (unsaved changes)");
    }
}
