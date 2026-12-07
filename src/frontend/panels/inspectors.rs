use super::super::{
    app::{Cmd, Tab, View},
    controller::Controller,
    theme::Theme,
};
use gpui::{prelude::*, *};
pub(in crate::frontend) fn inspectors(
    v: &View,
    c: &Controller,
    t: Theme,
    cx: &Context<View>,
) -> Div {
    let mut tabs = div().flex().flex_wrap().gap(px(2.)).p_1().bg(rgb(t.bar));
    for (i, (tab, label)) in [
        (Tab::Stack, "Stack"),
        (Tab::Ppu, "PPU"),
        (Tab::Timer, "Timer/IRQ"),
        (Tab::Tiles, "Tiles"),
        (Tab::Background, "BG"),
        (Tab::Window, "Window"),
        (Tab::Oam, "OAM"),
    ]
    .into_iter()
    .enumerate()
    {
        tabs = tabs.child(v.control(t, ("inspect", i), label, v.tab == tab, Cmd::Tab(tab), cx));
    }
    let mut content = t.scroll("inspector-scroll");
    let bus = c.cpu.frontend_bus();
    match v.tab {
        Tab::Stack => {
            let sp = c.cpu.frontend_sp();
            content = content.child(t.heading("ADDR     WORD     SP ±"));
            let start = sp.saturating_sub(32);
            let end = (sp as u32 + 96).min(0x10000);
            for a in (start as u32..end.saturating_sub(1)).step_by(2) {
                let a = a as u16;
                let word = match (bus.read_byte(a), bus.read_byte(a + 1)) {
                    (Some(lo), Some(hi)) => format!("{:04X}", u16::from_le_bytes([lo, hi])),
                    _ => "----".into(),
                };
                content = content.child(
                    t.mono(format!("{a:04X}     {word}     {:+}", a as i32 - sp as i32))
                        .h(px(18.))
                        .flex_none()
                        .px_1()
                        .bg(rgb(if a == sp { t.selected } else { t.panel })),
                );
            }
        }
        Tab::Ppu => {
            let p = &bus.ppu;
            for (n, x) in [
                ("LCDC", p.lcdc.0),
                ("STAT", p.stat),
                ("LY", p.ly),
                ("LYC", p.lyc),
                ("SCX", p.scx),
                ("SCY", p.scy),
                ("WX", p.wx),
                ("WY", p.wy),
                ("BGP", p.bgp),
                ("OBP0", p.obp0),
                ("OBP1", p.obp1),
            ] {
                content = content.child(t.field(n, format!("${x:02X} ({x})")));
            }
            content = content
                .child(t.field("Mode", (p.stat & 3).to_string()))
                .child(t.field("Line T-cycle", p.t.to_string()))
                .child(t.field("STAT IRQ", p.stat_irq.to_string()));
        }
        Tab::Timer => {
            for (n, a) in [
                ("DIV", 0xff04),
                ("TIMA", 0xff05),
                ("TMA", 0xff06),
                ("TAC", 0xff07),
                ("IF", 0xff0f),
                ("IE", 0xffff),
            ] {
                content = content.child(t.field(n, super::byte(c, a)));
            }
            content = content
                .child(t.field("Internal DIV", format!("{:04X}", bus.timer.div)))
                .child(t.field("DMA active", bus.dma.is_active().to_string()));
        }
        _ => {
            content = content.child(super::graphics::graphics(v, c, t, cx));
        }
    }
    t.panel().w(px(355.)).flex_none().child(tabs).child(content)
}
