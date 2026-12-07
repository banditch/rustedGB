use super::super::{
    app::{Cmd, Edit, View},
    controller::Controller,
    disassembler::decode,
    theme::Theme,
};
use gpui::{prelude::*, *};
pub(in crate::frontend) fn disassembly(
    v: &View,
    c: &Controller,
    t: Theme,
    cx: &Context<View>,
) -> Div {
    let pc = c.cpu.frontend_pc();
    let mut addr = v.disassembly.unwrap_or(pc);
    let bus = c.cpu.frontend_bus();
    let mut rows = t.scroll("instructions").track_scroll(&v.disassembly_scroll);
    for i in 0..96usize {
        let a = addr;
        let (len, text) = decode(
            bus.read_byte(a).unwrap_or(0xff),
            bus.read_byte(a.wrapping_add(1)).unwrap_or(0xff),
            bus.read_byte(a.wrapping_add(2)).unwrap_or(0xff),
            a,
        );
        let bytes = (0..len.max(1))
            .map(|j| super::byte(c, a.wrapping_add(j)))
            .collect::<Vec<_>>()
            .join(" ");
        let marked = c.breakpoints.contains(&a);
        rows = rows.child(
            div()
                .id(("instruction", i))
                .flex()
                .items_center()
                .h(px(19.))
                .flex_none()
                .px_1()
                .bg(rgb(if a == pc {
                    t.selected
                } else if i % 2 == 0 {
                    t.panel
                } else {
                    t.bg
                }))
                .cursor_pointer()
                .child(
                    t.mono(if marked {
                        "●"
                    } else if a == pc {
                        "▶"
                    } else {
                        "·"
                    })
                    .w(px(22.))
                    .flex_none()
                    .text_color(rgb(if marked { t.bad } else { t.accent })),
                )
                .child(t.mono(format!("{a:04X}")).w(px(55.)).flex_none())
                .child(
                    t.mono(bytes)
                        .w(px(86.))
                        .flex_none()
                        .text_color(rgb(t.muted)),
                )
                .child(t.mono(text))
                .on_click(cx.listener(move |v, _, w, cx| v.command(Cmd::Break(a), w, cx))),
        );
        addr = addr.wrapping_add(len.max(1));
    }
    t.panel()
        .flex_1()
        .child(
            t.bar()
                .child("Disassembly")
                .child(div().flex_1())
                .child(v.control(
                    t,
                    "dis-follow",
                    "Follow PC",
                    v.disassembly.is_none(),
                    Cmd::Follow,
                    cx,
                ))
                .child(v.control(
                    t,
                    "dis-goto",
                    "Go to…",
                    false,
                    Cmd::Edit(Edit::Disassembly),
                    cx,
                )),
        )
        .child(
            div()
                .flex()
                .h(px(19.))
                .flex_none()
                .items_center()
                .px_1()
                .bg(rgb(t.bar))
                .child(t.mono("BP").w(px(22.)).flex_none())
                .child(t.mono("ADDR").w(px(55.)).flex_none())
                .child(t.mono("BYTES").w(px(86.)).flex_none())
                .child(t.mono("INSTRUCTION")),
        )
        .child(rows)
}
