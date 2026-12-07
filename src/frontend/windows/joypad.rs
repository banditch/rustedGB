use super::super::{
    app::{Cmd, Session, View},
    controller::{JOYPAD_BUTTONS, button_name, key_label},
    panels::byte,
    theme::Theme,
};
use gpui::{prelude::*, *};

pub(in crate::frontend) fn joypad(v: &View, s: &Session, t: Theme, cx: &Context<View>) -> Div {
    let mut body = div()
        .flex()
        .flex_col()
        .size_full()
        .child(
            t.bar()
                .child("Joypad")
                .child(div().flex_1())
                .child(v.control(t, "reset-keys", "Reset keys", false, Cmd::ResetKeys, cx)),
        )
        .child(t.heading(format!("P1 {} | IF {} | {} pressed",
            byte(&s.runner.core, 0xff00), byte(&s.runner.core, 0xff0f),
            JOYPAD_BUTTONS.iter().filter(|&&b| s.input.is_pressed(b)).count())))
        .child(t.heading("Keyboard mapping"));
    let mut mapping = t.scroll("key-mapping");
    for (i, b) in JOYPAD_BUTTONS.into_iter().enumerate() {
        mapping = mapping.child(
            div()
                .flex()
                .items_center()
                .h(px(23.))
                .flex_none()
                .px_1()
                .bg(rgb(if s.input.is_pressed(b) {
                    t.selected
                } else {
                    t.panel
                }))
                .child(t.mono(button_name(b)).w(px(100.)))
                .child(v.control(
                    t,
                    ("key", i),
                    if s.input.remapping == Some(b) {
                        "Press key…".into()
                    } else {
                        key_label(s.input.key_for(b))
                    },
                    s.input.is_pressed(b),
                    Cmd::Remap(b),
                    cx,
                )),
        );
    }
    body = body.child(mapping);
    body.child(t.heading("Click a binding to change it; Esc cancels."))
}
