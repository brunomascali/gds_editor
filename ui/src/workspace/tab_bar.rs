use std::path::Path;

use gpui_kit::{
    AppContext, ClickEvent, Context, DragMoveEvent, EmptyView, EntityId, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, SharedString, StatefulInteractiveElement,
    Styled,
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
const EDGE_PX: f32 = 12.;
const GROUP: &str = "tab";

struct DraggedTab(EntityId);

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
                    .on_drag_move(cx.listener(
                        |this, event: &DragMoveEvent<DraggedTab>, _window, cx| {
                            let DraggedTab(id) = *event.drag(cx);
                            this.drag_tab(id, event.event.position.x, cx);
                        },
                    ))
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
        let this = cx.weak_entity();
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
            .on_drag(DraggedTab(id), move |_, _, window, cx| {
                let _ = this.update(cx, |this, cx| this.activate(index, window, cx));
                cx.new(|_| EmptyView)
            })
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

    fn drag_tab(&mut self, id: EntityId, x: Pixels, cx: &mut Context<Self>) {
        let position_of = |tabs: &[Tab], id| tabs.iter().position(|tab| tab.id() == id);
        let Some(from) = position_of(&self.tabs, id) else {
            return;
        };
        let scrolled = self.tabs_scroll.offset().x;
        let middles: Vec<Pixels> = (0..self.tabs.len())
            .filter_map(|index| self.tabs_scroll.bounds_for_item(index))
            .map(|bounds| bounds.center().x + scrolled)
            .collect();
        if middles.len() != self.tabs.len() {
            return;
        }
        let strip = self.tabs_scroll.bounds();
        let edges = (strip.left() + px(EDGE_PX), strip.right() - px(EDGE_PX));
        let to = dragged_to(&middles, edges, from, x);
        if to == from {
            return;
        }
        let active = self.tabs[self.active].id();
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = position_of(&self.tabs, active).unwrap_or(to);
        self.tabs_scroll.scroll_to_item(to);
        cx.notify();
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
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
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

fn dragged_to(
    middles: &[Pixels],
    (left, right): (Pixels, Pixels),
    from: usize,
    x: Pixels,
) -> usize {
    let (before, after) = (&middles[..from], &middles[from + 1..]);
    let passed_right = after.iter().take_while(|middle| x > **middle).count();
    let passed_left = before
        .iter()
        .rev()
        .take_while(|middle| x < **middle)
        .count();
    let to = from + passed_right - passed_left;
    if x > right {
        to.max((from + 1).min(middles.len() - 1))
    } else if x < left {
        to.min(from.saturating_sub(1))
    } else {
        to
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
    fn a_dragged_tab_moves_past_every_tab_whose_middle_it_crossed() {
        let middles = [50., 150., 250., 350.].map(px);
        let to = |from, x| dragged_to(&middles, (px(12.), px(388.)), from, px(x));
        assert_eq!(to(1, 180.), 1);
        assert_eq!(to(1, 240.), 1);
        assert_eq!(to(1, 260.), 2);
        assert_eq!(to(0, 900.), 3);
        assert_eq!(to(2, 140.), 1);
        assert_eq!(to(3, -10.), 0);
        assert_eq!(to(0, 5.), 0);
        assert_eq!(to(3, 395.), 3);
    }

    #[test]
    fn dragging_to_the_edge_moves_past_hidden_tabs_one_at_a_time() {
        let middles = [-150., -50., 50., 150., 250., 350.].map(px);
        let to = |from, x| dragged_to(&middles, (px(12.), px(188.)), from, px(x));
        assert_eq!(to(3, 180.), 3);
        assert_eq!(to(3, 190.), 4);
        assert_eq!(to(2, 20.), 2);
        assert_eq!(to(2, 5.), 1);
    }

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
