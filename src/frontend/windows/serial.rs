use super::super::{
    app::{Cmd, Session, View},
    panels::byte,
    serial_console::format_output,
    theme::Theme,
};
use gpui::{prelude::*, *};
pub(in crate::frontend) fn serial(v: &View, s: &Session, t: Theme, cx: &Context<View>) -> Div {
    let c = &s.runner.core;
    if s.auto_scroll {
        v.serial_scroll.scroll_to_bottom();
    }
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(
            t.bar()
                .child(v.control(
                    t,
                    "serial-mode",
                    if s.hex { "Hex" } else { "ASCII" },
                    s.hex,
                    Cmd::Hex,
                    cx,
                ))
                .child(v.control(t, "serial-clear", "Clear", false, Cmd::ClearSerial, cx))
                .child(v.control(t, "serial-copy", "Copy", false, Cmd::CopySerial, cx))
                .child(v.control(
                    t,
                    "serial-auto",
                    "Auto-scroll",
                    s.auto_scroll,
                    Cmd::AutoScroll,
                    cx,
                )),
        )
        .child(t.heading(format!(
            "SB {} | SC {} | {} bytes | {} discarded",
            byte(c, 0xff01),
            byte(c, 0xff02),
            c.serial_output.len(),
            c.serial_dropped
        )))
        .child(
            t.scroll("serial-data")
                .track_scroll(&v.serial_scroll)
                .child(t.mono(if c.serial_output.is_empty() {
                    "Waiting for serial output…".into()
                } else {
                    format_output(&c.serial_output, s.hex)
                })),
        )
}
