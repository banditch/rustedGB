use ux::u2;

const SCREEN_WIDTH: usize = 160;
const SCREEN_HEIGHT: usize = 144;

#[derive(Debug)]
pub struct PixelProcessingUnit {
    pub vram: [u8; 8192],
    pub oam: [u8; 160],

    pub lcdc: u8,
    pub stat: u8,
    pub scx: u8,
    pub scy: u8,
    pub ly: u8,
    pub lyc: u8,
    pub bgp: u8,
    pub obp0: u8,
    pub obp1: u8,
    pub wy: u8,
    pub wx: u8,

    pub t: u16,

    pub stat_irq: bool,

    window: (u8, bool),

    framebuffer: [[u2; SCREEN_WIDTH]; SCREEN_HEIGHT],
}

impl Default for PixelProcessingUnit {
    fn default() -> Self {
        PixelProcessingUnit {
            vram: [0x0; 8192],
            oam: [0x0; 160],
            lcdc: 0x0,
            stat: 0x4,
            scx: 0x0,
            scy: 0x0,
            ly: 0x0,
            lyc: 0x0,
            bgp: 0x0,
            obp0: 0x0,
            obp1: 0x0,
            wy: 0x0,
            wx: 0x0,
            t: 0x0,
            stat_irq: false,
            window: (0x0, false),
            framebuffer: [[u2::new(0); SCREEN_WIDTH]; SCREEN_HEIGHT],
        }
    }
}

impl PixelProcessingUnit {
    pub fn is_vram_accessible(&self) -> bool {
        self.stat & 0x03 != 3 || self.lcdc & 0x80 == 0
    }

    pub fn is_oam_accessible(&self) -> bool {
        self.stat & 0x03 < 2 || self.lcdc & 0x80 == 0
    }

    pub fn set_lcdc(&mut self, byte: u8) -> bool {
        let (new, lc): (bool, bool) = (byte & 0x80 != 0, self.lcdc & 0x80 != 0);
        let mut res = false;
        self.lcdc = byte;
        if new != lc {
            self.window = (0, false);
            self.t = 0;
            self.ly = 0;

            if new {
                self.stat = (self.stat & 0xFC) | 0x2;
                self.update_stat();
                res = self.stat_req();
            } else {
                self.stat = self.stat & 0xFC;
                self.stat_irq = false;
                self.update_stat();
            }
        }
        return res;
    }

    pub fn stat_req(&mut self) -> bool {
        if self.lcdc & 0x80 == 0 {
            self.stat_irq = false;
            return false;
        }
        let mode = self.stat & 0x03;
        let res;
        let sig: bool = (self.stat & 0x8 != 0 && mode == 0)
            || (self.stat & 0x10 != 0 && mode == 1)
            || (self.stat & 0x20 != 0 && mode == 2)
            || (self.stat & 0x40 != 0 && self.lyc == self.ly);
        res = !self.stat_irq && sig;
        self.stat_irq = sig;
        return res;
    }

    fn update_stat(&mut self) {
        if self.ly == self.lyc {
            self.stat |= 0x4
        } else {
            self.stat &= !0x4
        }
    }

    pub fn set_lyc(&mut self, byte: u8) {
        self.lyc = byte;
        self.update_stat();
    }

    pub fn tick(&mut self, cycles: u16) -> u8 {
        if self.lcdc & 0x80 == 0 {
            self.stat_irq = false;
            return 0;
        }

        let mut res: u8 = 0;
        let mut remaining = cycles as u32;

        loop {
            let mode: u8 = if self.ly >= 144 {
                1
            } else if self.t < 80 {
                2
            } else if self.t < 252 {
                3
            } else {
                0
            };

            if mode == 0x2 && self.t == 0x0 && self.ly == self.wy {
                self.window.1 = true;
            }

            self.stat = (self.stat & !0x03) | mode;

            if self.stat_req() {
                res |= 0x02;
            }

            if remaining == 0 {
                break;
            }

            let next_boundary: u16 = match mode {
                2 => 80,
                3 => 252,
                _ => 456,
            };

            let advance = remaining.min((next_boundary - self.t) as u32);

            self.t += advance as u16;
            remaining -= advance;

            if mode == 0x3 && self.t == 252 {
                self.render_bg_scanline();
                self.render_window_scanline();
            }

            if self.t == 456 {
                self.t = 0;
                if self.ly == 153 {
                    self.ly = 0;
                    self.window = (0, false);
                } else {
                    self.ly += 1;
                }
                self.update_stat();
                if self.ly == 144 {
                    res |= 0x01;
                }
            }
        }
        res
    }

    fn tile_data_address(&self, tile_id: u8) -> u16 {
        if self.lcdc & 0x10 != 0 {
            0x8000 + tile_id as u16 * 16
        } else {
            //SIGNED
            (0x9000 + (tile_id as i8 as i32 * 16)) as u16
        }
    }

    fn decode_tile_row(low: u8, high: u8) -> [u2; 8] {
        let mut res = [u2::new(0); 8];
        for i in 0..8 {
            res[i] = u2::new((((high >> 7 - i) & 0x01) << 1) | ((low >> 7 - i) & 0x01));
        }
        return res;
    }

    fn get_tile_row(&self, tile_id: u8, row: u8) -> [u2; 8] {
        let addr: u16 = self.tile_data_address(tile_id) + (row as u16 * 2);
        let (low, high) = (
            self.vram[(addr - 0x8000) as usize],
            self.vram[(addr + 1 - 0x8000) as usize],
        );
        return Self::decode_tile_row(low, high);
    }

    fn apply_palette(palette: u8, color: u2) -> u2 {
        return u2::new(palette >> u8::from(color) * 2 & 0x3);
    }

    fn bg_tile_map_address(&self) -> u16 {
        return if self.lcdc & 0x8 == 0 { 0x9800 } else { 0x9C00 };
    }

    fn get_tile_id(&self, map_address: u16, tile_x: u8, tile_y: u8) -> u8 {
        return self.vram[map_address as usize + 32 * tile_y as usize + tile_x as usize - 0x8000];
    }

    fn get_tile_map_pixel(&self, map_address: u16, x: u8, y: u8) -> u2 {
        let tile: (u8, u8) = (x / 8, y / 8);
        let pixel: (u8, u8) = (x % 8, y % 8);
        return self.get_tile_row(self.get_tile_id(map_address, tile.0, tile.1), pixel.1)
            [pixel.0 as usize];
    }

    fn window_tile_map_address(&self) -> u16 {
        return if self.lcdc & 0x40 == 0 {
            0x9800
        } else {
            0x9C00
        };
    }
}

impl PixelProcessingUnit {
    fn render_bg_scanline(&mut self) {
        if self.ly as usize >= SCREEN_HEIGHT {
            return;
        }

        if self.lcdc & 0x1 == 0 {
            self.framebuffer[self.ly as usize].fill(u2::new(0));
            return;
        }

        for i in 0..SCREEN_WIDTH {
            let pixel = self.get_tile_map_pixel(
                self.bg_tile_map_address(),
                (i as u8).wrapping_add(self.scx),
                self.ly.wrapping_add(self.scy),
            );
            let color = Self::apply_palette(self.bgp, pixel);
            self.framebuffer[self.ly as usize][i] = color;
        }
    }

    fn render_window_scanline(&mut self) {
        if self.ly as usize >= SCREEN_HEIGHT
            || self.lcdc & 0x1 == 0
            || self.lcdc & 0x20 == 0
            || !self.window.1
        {
            return;
        }

        let x: i16 = self.wx as i16 - 7;

        if x >= SCREEN_WIDTH as i16 {
            return;
        }

        for i in x.max(0)..SCREEN_WIDTH as i16 {
            let pixel = self.get_tile_map_pixel(
                self.window_tile_map_address(),
                (i - x) as u8,
                self.window.0,
            );
            let color = Self::apply_palette(self.bgp, pixel);
            self.framebuffer[self.ly as usize][i as usize] = color;
        }

        self.window.0 += 1;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cpu/ppu.rs"]
mod tests;
