use ux::u2;

pub const PALETTE: [u32; 4] = [0x9BBC0F, 0x8BAC0F, 0x306230, 0x0F380F];
pub fn shade_to_rgb(shade: u2) -> u32 {
    PALETTE[u8::from(shade) as usize]
}
pub fn framebuffer_image(frame: &[[u2; 160]; 144]) -> Vec<u32> {
    frame.iter().flatten().copied().map(shade_to_rgb).collect()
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
        assert_eq!(im[23039], shade_to_rgb(u2::new(3)));
    }
}
