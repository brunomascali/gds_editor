use std::rc::Rc;

use gpui_kit::{
    App, ParentElement, Window,
    component::{
        WindowExt,
        button::{Button, ButtonVariants},
        dialog::DialogFooter,
    },
};

pub fn confirm_discard(
    description: String,
    discard_label: &'static str,
    on_discard: impl Fn(&mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let on_discard = Rc::new(on_discard);
    let discard_focus = cx.focus_handle();
    window.open_alert_dialog(cx, move |dialog, _, _| {
        let enter_focus = discard_focus.clone();
        let on_enter = on_discard.clone();
        let on_click = on_discard.clone();
        dialog
            .title("Discard unsaved changes?")
            .description(description.clone())
            .on_ok(move |_, window, cx| {
                if enter_focus.is_focused(window) {
                    run_after_closing(on_enter.clone(), window, cx);
                }
                true
            })
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new("keep")
                            .label("Cancel")
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("discard")
                            .primary()
                            .label(discard_label)
                            .track_focus(&discard_focus)
                            .on_click(move |_, window, cx| {
                                window.close_dialog(cx);
                                run_after_closing(on_click.clone(), window, cx);
                            }),
                    ),
            )
    });
}

fn run_after_closing(
    on_discard: Rc<impl Fn(&mut Window, &mut App) + 'static>,
    window: &mut Window,
    cx: &mut App,
) {
    window.defer(cx, move |window, cx| on_discard(window, cx));
}
