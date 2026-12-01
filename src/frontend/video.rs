use eframe::egui::{Color32, ColorImage};
use ux::u2;

pub const PALETTE: [u32; 4] = [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F];
pub fn shade_to_rgb(shade: u2) -> u32 {
    PALETTE[u8::from(shade) as usize]
}
pub fn color(shade: u2) -> Color32 {
    let rgb = shade_to_rgb(shade);
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}
pub fn framebuffer_image(frame: &[[u2; 160]; 144]) -> ColorImage {
    let mut image = ColorImage::new([160, 144], Color32::BLACK);
    for (dst, src) in image.pixels.iter_mut().zip(frame.iter().flatten()) {
        *dst = color(*src);
    }
    image
}
pub fn tile_pixel(vram: &[u8], offset: usize, x: usize, y: usize) -> u2 {
    let bit = 7 - x;
    let low = vram[offset + y * 2];
    let high = vram[offset + y * 2 + 1];
    u2::new(((high >> bit & 1) << 1) | (low >> bit & 1))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_mapping() {
        for i in 0..4 {
            assert_eq!(shade_to_rgb(u2::new(i)), PALETTE[i as usize]);
        }
    }
    #[test]
    fn framebuffer_order() {
        let mut f = [[u2::new(0); 160]; 144];
        f[143][159] = u2::new(3);
        let im = framebuffer_image(&f);
        assert_eq!(im.pixels[23039], color(u2::new(3)));
    }
}
