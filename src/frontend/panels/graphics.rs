use super::super::{
    app::{Cmd, Tab, View},
    controller::Controller,
    theme::Theme,
    video::{shade_to_rgb, tile_pixel},
    windows::{PixelGeometry, pixels, pixels_rgb},
};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};
use ux::u2;
fn wrapped_span(start: usize, length: usize) -> [(usize, usize); 2] {
    let first = length.min(256 - start);
    [(start, first), (0, length - first)]
}
fn palette_shade(palette: u8, index: u2) -> u2 {
    u2::new((palette >> (u8::from(index) * 2)) & 3)
}
fn map_image(vram: &[u8], map: usize, unsigned: bool, palette: u8) -> Vec<u2> {
    let mut image = vec![u2::new(0); 256 * 256];
    for y in 0..256 {
        for x in 0..256 {
            let id = vram[map + y / 8 * 32 + x / 8];
            let off = if unsigned {
                id as usize * 16
            } else {
                (0x1000i32 + id as i8 as i32 * 16) as usize
            };
            image[y * 256 + x] = palette_shade(palette, tile_pixel(vram, off, x % 8, y % 8));
        }
    }
    image
}
pub(super) fn graphics(v: &View, c: &Controller, t: Theme, cx: &Context<View>) -> Div {
    let p = &c.cpu.frontend_bus().ppu;
    let mut body = div().flex().flex_col().flex_none();
    if v.tab == Tab::Oam {
        let h = if p.lcdc.0 & 4 != 0 { 16 } else { 8 };
        body = body.child(t.heading("OBJ  X    Y    TILE FLAG  PAL  PRI"));
        for (i, o) in p.oam.chunks_exact(4).enumerate() {
            let palette = if o[3] & 0x10 != 0 { p.obp1 } else { p.obp0 };
            let base = if h == 16 { o[2] & 0xfe } else { o[2] };
            let mut im = Vec::new();
            for y in 0..h {
                for x in 0..8 {
                    let sy = if o[3] & 0x40 != 0 { h - 1 - y } else { y };
                    let sx = if o[3] & 0x20 != 0 { 7 - x } else { x };
                    let idx = tile_pixel(&p.vram, base as usize * 16 + sy / 8 * 16, sx, sy % 8);
                    im.push(if u8::from(idx) == 0 {
                        if (x + y) % 2 == 0 { 0x9a9a9a } else { 0xd5d5d5 }
                    } else {
                        shade_to_rgb(palette_shade(palette, idx))
                    });
                }
            }
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .h(px((h * 2) as f32))
                    .flex_none()
                    .child(t.mono(format!(
                        "{i:02} {:4} {:4}  {:02X}   {:02X}   {}    {}",
                        o[1] as i16 - 8,
                        o[0] as i16 - 16,
                        o[2],
                        o[3],
                        if o[3] & 0x10 != 0 { 1 } else { 0 },
                        if o[3] & 0x80 != 0 { "BG" } else { "FG" }
                    )))
                    .child(div().w(px(20.)).h(px((h * 2) as f32)).child(pixels_rgb(
                        im,
                        8,
                        h,
                        false,
                        vec![],
                        None,
                    ))),
            );
        }
        return body;
    }
    let tiles = v.tab == Tab::Tiles;
    let bg = v.tab == Tab::Background;
    let map = if p.lcdc.0 & (if bg { 8 } else { 64 }) != 0 {
        0x1c00
    } else {
        0x1800
    };
    let unsigned = p.lcdc.0 & 16 != 0;
    let (im, w, h, outline) = if tiles {
        let mut im = vec![u2::new(0); 128 * 192];
        for n in 0..384 {
            for y in 0..8 {
                for x in 0..8 {
                    im[(n / 16 * 8 + y) * 128 + n % 16 * 8 + x] = tile_pixel(&p.vram, n * 16, x, y);
                }
            }
        }
        (im, 128, 192, vec![(v.tile % 16 * 8, v.tile / 16 * 8, 8, 8)])
    } else {
        let mut outline = Vec::new();
        if bg {
            for (x, w) in wrapped_span(p.scx as usize, 160) {
                for (y, h) in wrapped_span(p.scy as usize, 144) {
                    outline.push((x, y, w, h));
                }
            }
        }
        (map_image(&p.vram, map, unsigned, p.bgp), 256, 256, outline)
    };
    let mut tools = t
        .bar()
        .child(v.control(t, "grid", "Grid", v.grid, Cmd::Grid, cx));
    for z in 0..=4u8 {
        tools = tools.child(v.control(
            t,
            ("zoom", z as usize),
            if z == 0 {
                "Fit".into()
            } else {
                format!("{z}×")
            },
            v.zoom == z,
            Cmd::Zoom(z),
            cx,
        ));
    }
    body = body.child(tools).child(t.heading(if tiles {
        "384 tiles · $8000–$97FF".into()
    } else {
        format!(
            "Map ${:04X} · {}",
            map + 0x8000,
            if unsigned { "unsigned" } else { "signed" }
        )
    }));
    let zoom = if v.zoom == 0 {
        (320.0 / w as f32).min(210.0 / h as f32)
    } else {
        v.zoom as f32
    };
    let geometry: PixelGeometry = Rc::new(Cell::new((0.0, 0.0, 0.0)));
    let click = geometry.clone();
    let image = div()
        .id("graphics-pixels")
        .w(px(w as f32 * zoom))
        .h(px(h as f32 * zoom))
        .flex_none()
        .child(pixels_rgb(
            im.into_iter().map(shade_to_rgb).collect(),
            w,
            h,
            v.grid,
            outline,
            Some(geometry),
        ))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |v, event: &MouseDownEvent, window, cx| {
                if !tiles {
                    return;
                }
                let (left, top, scale) = click.get();
                if scale <= 0.0 {
                    return;
                }
                let ex: f32 = event.position.x.into();
                let ey: f32 = event.position.y.into();
                let x = (ex - left) / scale;
                let y = (ey - top) / scale;
                if x >= 0.0 && x < 128.0 && y >= 0.0 && y < 192.0 {
                    let tile = (y as usize / 8) * 16 + x as usize / 8;
                    v.command(Cmd::SelectTile(tile), window, cx);
                }
            }),
        );
    body = body.child(image);
    if tiles {
        let mut preview = Vec::new();
        for y in 0..8 {
            for x in 0..8 {
                preview.push(tile_pixel(&p.vram, v.tile * 16, x, y));
            }
        }
        body = body
            .child(
                t.bar()
                    .child(v.control(t, "tile-prev", "‹", false, Cmd::Tile(-1), cx))
                    .child(t.mono(format!("Tile {} / ${:04X}", v.tile, 0x8000 + v.tile * 16)))
                    .child(v.control(t, "tile-next", "›", false, Cmd::Tile(1), cx)),
            )
            .child(
                div()
                    .w(px(64.))
                    .h(px(64.))
                    .child(pixels(preview, 8, 8, true, vec![])),
            );
        for y in 0..8 {
            let off = v.tile * 16 + y * 2;
            body = body.child(t.mono(format!("{y}: {:02X} {:02X}", p.vram[off], p.vram[off + 1])));
        }
    } else {
        body = body
            .child(t.field(
                "Enabled",
                (p.lcdc.0 & 1 != 0 && (bg || p.lcdc.0 & 0x20 != 0)).to_string(),
            ))
            .child(t.field("BGP", format!("{:02X}", p.bgp)))
            .child(t.field(
                if bg { "SCX / SCY" } else { "WX / WY" },
                if bg {
                    format!("{} / {}", p.scx, p.scy)
                } else {
                    format!("{} / {}", p.wx, p.wy)
                },
            ));
        if !bg {
            body = body.child(t.field("Screen origin", format!("({}, {})", p.wx as i16 - 7, p.wy)));
        }
    }
    body
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn map_viewport_wrap() {
        assert_eq!(wrapped_span(0, 160), [(0, 160), (0, 0)]);
        assert_eq!(wrapped_span(250, 160), [(250, 6), (0, 154)]);
        assert_eq!(wrapped_span(112, 144), [(112, 144), (0, 0)]);
    }
    #[::core::prelude::v1::test]
    fn map_signed_tile() {
        let mut vram = [0; 8192];
        vram[0x1800] = 0xff;
        vram[0xff0] = 0x80;
        assert_eq!(map_image(&vram, 0x1800, false, 0xe4)[0], u2::new(1));
    }
}
