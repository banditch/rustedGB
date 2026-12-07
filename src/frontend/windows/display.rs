//! Nearest-neighbour framebuffer and graphics-inspector rendering.
use super::super::{
    app::{Session, View},
    controller::Controller,
    theme::Theme,
    video::{framebuffer_image, shade_to_rgb},
};
use gpui::{prelude::*, *};
use std::{cell::Cell, rc::Rc};
use ux::u2;

// Optional geometry for mapping clicks into the original pixel coordinates.
pub(in crate::frontend) type PixelGeometry = Rc<Cell<(f32, f32, f32)>>;

pub(in crate::frontend) fn pixels(
    data: Vec<u2>,
    w: usize,
    h: usize,
    grid: bool,
    outline: Vec<(usize, usize, usize, usize)>,
) -> impl IntoElement {
    pixels_rgb(
        data.into_iter().map(shade_to_rgb).collect(),
        w,
        h,
        grid,
        outline,
        None,
    )
}

pub(in crate::frontend) fn pixels_rgb(
    data: Vec<u32>,
    w: usize,
    h: usize,
    grid: bool,
    outline: Vec<(usize, usize, usize, usize)>,
    geometry: Option<PixelGeometry>,
) -> impl IntoElement {
    pixels_rgb_scaled(data, w, h, grid, outline, geometry, true)
}

fn pixels_rgb_scaled(
    data: Vec<u32>,
    w: usize,
    h: usize,
    grid: bool,
    outline: Vec<(usize, usize, usize, usize)>,
    geometry: Option<PixelGeometry>,
    integer_scale: bool,
) -> impl IntoElement {
    // Merge matching horizontal runs across consecutive rows before painting.
    let mut rectangles: Vec<(usize, usize, usize, usize, u32)> = Vec::new();
    let mut previous = std::collections::HashMap::new();
    for y in 0..h {
        let mut current = std::collections::HashMap::new();
        let mut x = 0;
        while x < w {
            let color = data[y * w + x];
            let mut end = x + 1;
            while end < w && data[y * w + end] == color {
                end += 1;
            }
            let key = (x, end, color);
            let index: usize = if let Some(&index) = previous.get(&key) {
                rectangles[index as usize].3 += 1;
                index
            } else {
                rectangles.push((x, y, end - x, 1, color));
                rectangles.len() - 1
            };
            current.insert(key, index);
            x = end;
        }
        previous = current;
    }
    canvas(
        move |bounds, _, _| {
            let bw: f32 = bounds.size.width.into();
            let bh: f32 = bounds.size.height.into();
            let available = (bw / w as f32).min(bh / h as f32);
            let scale = if integer_scale && available >= 1.0 {
                available.floor()
            } else {
                available.max(0.0)
            };
            let origin = bounds.origin
                + point(
                    px((bw - w as f32 * scale) / 2.0),
                    px((bh - h as f32 * scale) / 2.0),
                );
            if let Some(g) = &geometry {
                g.set((origin.x.into(), origin.y.into(), scale));
            }
            (origin, scale)
        },
        move |_, (origin, scale), window, _| {
            if scale == 0.0 {
                return;
            }
            let mut rect = |x: f32, y: f32, ww: f32, hh: f32, color: u32| {
                window.paint_quad(fill(
                    Bounds {
                        origin: origin + point(px(x * scale), px(y * scale)),
                        size: size(px(ww * scale), px(hh * scale)),
                    },
                    rgb(color),
                ));
            };
            for &(x, y, width, height, color) in &rectangles {
                rect(x as f32, y as f32, width as f32, height as f32, color);
            }
            let thin = 1.0 / scale;
            if grid {
                for x in (8..w).step_by(8) {
                    rect(x as f32, 0.0, thin, h as f32, 0x26342a);
                }
                for y in (8..h).step_by(8) {
                    rect(0.0, y as f32, w as f32, thin, 0x26342a);
                }
            }
            for &(x, y, ww, hh) in &outline {
                if ww == 0 || hh == 0 {
                    continue;
                }
                let (x, y, ww, hh) = (x as f32, y as f32, ww as f32, hh as f32);
                let tx = thin.min(ww);
                let ty = thin.min(hh);
                rect(x, y, ww, ty, 0xffffff);
                rect(x, y + hh - ty, ww, ty, 0xffffff);
                rect(x, y, tx, hh, 0xffffff);
                rect(x + ww - tx, y, tx, hh, 0xffffff);
            }
        },
    )
    .size_full()
}

pub(in crate::frontend) fn display_surface(c: &Controller) -> Div {
    let mut surface = div()
        .relative()
        .flex_1()
        .min_h_0()
        .min_w_0()
        .bg(rgb(0x151719))
        .child(pixels_rgb(
            framebuffer_image(&c.display_frame),
            160,
            144,
            false,
            vec![],
            None,
        ));
    if c.rom.is_none() {
        surface = surface.child(
            div()
                .absolute()
                .bottom(px(8.0))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .text_color(rgb(0xffffff))
                .text_size(px(11.0))
                .child("Open ROM — ⌘O"),
        );
    }
    surface
}

pub(in crate::frontend) fn display(_v: &View, s: &Session, _t: Theme, _cx: &Context<View>) -> Div {
    div().size_full().bg(rgb(0x000000)).child(pixels_rgb_scaled(
        framebuffer_image(&s.runner.core.display_frame),
        160,
        144,
        false,
        vec![],
        None,
        false,
    ))
}
