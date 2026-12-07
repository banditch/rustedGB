use super::super::{
    app::{Cmd, Edit, View},
    controller::Controller,
    theme::Theme,
};
use gpui::{prelude::*, *};
pub(in crate::frontend) fn processor(
    v: &View,
    c: &Controller,
    t: Theme,
    cx: &Context<View>,
) -> Div {
    let [af, bc, de, hl] = c.cpu.frontend_pairs();
    let (ime, halt, stop) = c.cpu.frontend_status();
    let mut registers = div().flex().flex_col();
    for (n, x) in [
        ("AF", af),
        ("BC", bc),
        ("DE", de),
        ("HL", hl),
        ("SP", c.cpu.frontend_sp()),
        ("PC", c.cpu.frontend_pc()),
    ] {
        registers = registers.child(t.field(n, format!("{x:04X}")));
    }
    registers = registers
        .child(t.field(
            "Flags",
            format!(
                "Z{} N{} H{} C{}",
                (af >> 7) & 1,
                (af >> 6) & 1,
                (af >> 5) & 1,
                (af >> 4) & 1
            ),
        ))
        .child(t.field(
            "IME/HALT/STOP",
            format!("{}/{}/{}", ime as u8, halt as u8, stop as u8),
        ));
    let mut bp = t.scroll("breakpoints");
    let mut list: Vec<_> = c.breakpoints.iter().copied().collect();
    list.sort_unstable();
    for a in list {
        bp = bp.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(19.))
                .flex_none()
                .child(t.mono(format!("● ${a:04X}")).text_color(rgb(t.bad)))
                .child(v.control(t, ("break", a as usize), "×", false, Cmd::Break(a), cx)),
        );
    }
    if c.breakpoints.is_empty() {
        bp = bp.child(t.mono("No breakpoints").text_color(rgb(t.muted)));
    }
    t.panel()
        .w(px(220.))
        .flex_none()
        .child(t.heading("Processor / SM83"))
        .child(registers)
        .child(
            t.bar()
                .child("Breakpoints")
                .child(div().flex_1())
                .child(v.control(t, "bp-add", "+", false, Cmd::Edit(Edit::Breakpoint), cx))
                .child(v.control(t, "bp-clear", "Clear", false, Cmd::ClearBreaks, cx)),
        )
        .child(bp)
}
