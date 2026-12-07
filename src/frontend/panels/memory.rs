use super::super::{
    app::{Cmd, Edit, View},
    controller::Controller,
    theme::Theme,
};
use gpui::{prelude::*, *};

pub(in crate::frontend) fn memory(v: &View, c: &Controller, t: Theme, cx: &Context<View>) -> Div {
    let pc = c.cpu.frontend_pc();
    let sp = c.cpu.frontend_sp();
    let selected = v.selected.unwrap_or(pc);
    let bus = c.cpu.frontend_bus();
    let val = bus.read_byte(selected);
    let mut bar = t
        .bar()
        .child("Memory")
        .child(div().flex_1())
        .child(v.control(t, "mem-prev", "‹", false, Cmd::Page(-256), cx))
        .child(v.control(t, "mem-next", "›", false, Cmd::Page(256), cx))
        .child(v.control(
            t,
            "mem-goto",
            format!("${:04X}", v.address),
            false,
            Cmd::Edit(Edit::Memory),
            cx,
        ))
        .child(v.control(t, "mem-pc", "PC", false, Cmd::Address(pc), cx))
        .child(v.control(t, "mem-sp", "SP", false, Cmd::Address(sp), cx));
    let mut regions = t.bar();
    for (i, (name, a)) in [
        ("ROM", 0x0000),
        ("VRAM", 0x8000),
        ("SRAM", 0xa000),
        ("WRAM", 0xc000),
        ("OAM", 0xfe00),
        ("I/O", 0xff00),
        ("HRAM", 0xff80),
    ]
    .into_iter()
    .enumerate()
    {
        regions = regions.child(v.control(t, ("region", i), name, false, Cmd::Address(a), cx));
    }
    let cell = |text: String| t.mono(text).w(px(25.)).flex_none();
    let mut header = div()
        .flex()
        .h(px(20.))
        .flex_none()
        .items_center()
        .bg(rgb(t.bar))
        .px_1()
        .child(t.mono("ADDR").w(px(54.)).flex_none());
    for i in 0..16 {
        header = header.child(cell(format!("{i:02X}")));
    }
    header = header.child(t.mono("ASCII").pl_2());
    let mut rows = t.scroll("memory-scroll").child(header);
    for row in 0..16u16 {
        let a = v.address.min(0xff00) & 0xfff0;
        let a = a + row * 16;
        let mut r = div()
            .flex()
            .items_center()
            .h(px(19.))
            .flex_none()
            .px_1()
            .bg(rgb(if row % 2 == 0 { t.panel } else { t.bg }))
            .child(
                t.mono(format!("{a:04X}"))
                    .w(px(54.))
                    .flex_none()
                    .text_color(rgb(t.muted)),
            );
        let mut ascii = String::new();
        for i in 0..16u16 {
            let addr = a + i;
            let value = bus.read_byte(addr);
            let color = match (addr == pc, addr == sp) {
                (true, true) => t.both,
                (true, false) => t.selected,
                (false, true) => {
                    if t.panel == 0xfcfcfd {
                        0xd7eddd
                    } else {
                        0x294838
                    }
                }
                _ => {
                    if row % 2 == 0 {
                        t.panel
                    } else {
                        t.bg
                    }
                }
            };
            let outline = if selected == addr { t.accent } else { color };
            let label = value
                .map(|b| format!("{b:02X}"))
                .unwrap_or_else(|| "--".into());
            ascii.push(
                value
                    .filter(|b| (32..=126).contains(b))
                    .map(char::from)
                    .unwrap_or('.'),
            );
            r = r.child(
                div()
                    .id(("byte", addr as usize))
                    .w(px(25.))
                    .h(px(19.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .bg(rgb(color))
                    .border_1()
                    .border_color(rgb(outline))
                    .cursor_pointer()
                    .child(t.mono(label))
                    .on_click(cx.listener(move |v, _, w, cx| v.command(Cmd::Select(addr), w, cx))),
            );
        }
        rows = rows.child(r.child(t.mono(ascii).pl_2().border_l_1().border_color(rgb(t.line))));
    }
    bar = bar.child(div().w(px(2.)));
    t.panel()
        .flex_1()
        .child(bar)
        .child(regions)
        .child(t.heading(format!(
                "${selected:04X}   HEX {}   DEC {}   ASCII {}   {}{}",
                val.map(|x| format!("{x:02X}"))
                    .unwrap_or_else(|| "--".into()),
                val.map(|x| x.to_string()).unwrap_or_else(|| "--".into()),
                val.filter(|x| (32..=126).contains(x))
                    .map(char::from)
                    .unwrap_or('.'),
                if selected == pc { "PC " } else { "" },
                if selected == sp { "SP" } else { "" }
            )))
        .child(rows)
}
