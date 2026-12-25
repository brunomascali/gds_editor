use gds::Library;
use gpui_kit::{
    AppContext, Context, Entity, IntoElement, ParentElement, Render, SharedString, Styled, Window,
    component::{
        Sizable,
        combobox::{Combobox, ComboboxEvent, ComboboxState},
        searchable_list::SearchableVec,
    },
    div, px, rgb,
};

use crate::{canvas::cell_view::CellView, theme::colors};

type CellNames = SearchableVec<SharedString>;

pub struct CellSelector {
    cell_view: Entity<CellView>,
    combobox: Entity<ComboboxState<CellNames>>,
    names: Vec<SharedString>,
}

fn cell_names(library: &Library) -> Vec<SharedString> {
    let mut names: Vec<SharedString> = library
        .cells
        .iter()
        .map(|cell| cell.name.clone().into())
        .collect();
    names.sort();
    names
}

impl CellSelector {
    pub fn new(
        library: &Entity<Library>,
        cell_view: Entity<CellView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let names = cell_names(library.read(cx));

        let combobox = cx.new(|cx| {
            ComboboxState::new(SearchableVec::new(names.clone()), vec![], window, cx)
                .searchable(true)
        });
        cx.subscribe_in(&combobox, window, Self::on_combobox_event)
            .detach();
        cx.observe_in(library, window, |this, library, window, cx| {
            this.show_names(cell_names(library.read(cx)), window, cx)
        })
        .detach();
        cx.observe_in(&cell_view, window, |this, _, window, cx| {
            this.show_current_cell(window, cx)
        })
        .detach();

        let this = Self {
            cell_view,
            combobox,
            names,
        };
        this.show_current_cell(window, cx);
        this
    }

    fn on_combobox_event(
        &mut self,
        combobox: &Entity<ComboboxState<CellNames>>,
        event: &ComboboxEvent<CellNames>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ComboboxEvent::Change(names) = event else {
            return;
        };
        let Some(name) = names.first() else {
            return;
        };
        self.cell_view.update(cx, |view, cx| {
            view.set_current_cell(name, cx);
            view.focus(window, cx);
        });
        combobox.update(cx, |state, cx| state.set_selected_values(names, window, cx));
    }

    fn show_names(
        &mut self,
        names: Vec<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if names == self.names {
            return;
        }
        self.names = names.clone();
        let current: SharedString = self.cell_view.read(cx).current_cell().to_string().into();
        self.combobox.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(names), window, cx);
            state.set_selected_values(&[current], window, cx);
        });
    }

    fn show_current_cell(&self, window: &mut Window, cx: &mut Context<Self>) {
        let current: SharedString = self.cell_view.read(cx).current_cell().to_string().into();
        if self.combobox.read(cx).selected_value().as_ref() == Some(&current) {
            return;
        }
        self.combobox.update(cx, |state, cx| {
            state.set_selected_values(&[current], window, cx)
        });
    }
}

impl Render for CellSelector {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().w_full().px_2().child(
            Combobox::new(&self.combobox)
                .small()
                .w_full()
                .h(px(28.))
                .px_2()
                .rounded(px(4.))
                .bg(rgb(colors::BACKGROUND))
                .border_color(rgb(colors::BORDER))
                .text_size(px(13.))
                .text_color(rgb(colors::SELECTION))
                .cursor_pointer()
                .menu_max_h(px(320.))
                .search_placeholder("Search cells"),
        )
    }
}
