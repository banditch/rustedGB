use ux::u2;

use crate::bus::PostBootDmg;

pub const SCREEN_WIDTH: usize = 160;
pub const SCREEN_HEIGHT: usize = 144;

#[derive(Debug, Default, Clone, Copy)]
struct Object {
    y: u8,
    x: u8,
    tile_id: u8,
    flags: u8,
}

#[derive(Debug)]
pub struct PixelProcessingUnit {
    pub vram: [u8; 8192],
    pub oam: [u8; 160],

    pub lcdc: (u8, bool),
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

    objects: ([Object; 10], usize),

    framebuffer: [[u2; SCREEN_WIDTH]; SCREEN_HEIGHT],

    bg_color_indices: [u2; SCREEN_WIDTH],

    ready: bool,

    mode3_end: u16,
}

impl PostBootDmg for PixelProcessingUnit {
    fn post() -> Self {
        let mut ppu = PixelProcessingUnit::default();

        ppu.lcdc.0 = 0x91;
        ppu.stat = 0x05;
        ppu.bgp = 0xFC;
        ppu.obp0 = 0xFF;
        ppu.obp1 = 0xFF;

        ppu
    }
}

impl Default for PixelProcessingUnit {
    fn default() -> Self {
        PixelProcessingUnit {
            vram: [0x0; 8192],
            oam: [0x0; 160],
            lcdc: (0x0, false),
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
            objects: ([Object::default(); 10], 0x0),
            framebuffer: [[u2::new(0); SCREEN_WIDTH]; SCREEN_HEIGHT],
            bg_color_indices: [u2::new(0); SCREEN_WIDTH],
            ready: false,
            mode3_end: 0xFE,
        }
    }
}

impl PixelProcessingUnit {
    fn begin_scanline(&mut self) {
        if self.ly < 144 && self.ly == self.wy {
            self.window.1 = true;
        }
    }

    pub fn is_vram_accessible(&self) -> bool {
        if self.lcdc.0 & 0x80 == 0 || self.ly >= 144 {
            return true;
        }

        let start = if self.lcdc.1 { 82 } else { 80 };

        self.t < start || self.t >= self.mode3_end
    }

    pub fn is_oam_accessible(&self) -> bool {
        if self.lcdc.0 & 0x80 == 0 || self.ly >= 144 {
            return true;
        }

        if self.lcdc.1 {
            self.t < 82 || self.t >= self.mode3_end
        } else {
            self.t >= self.mode3_end
        }
    }

    pub fn set_lcdc(&mut self, byte: u8) -> bool {
        let (new, lc): (bool, bool) = (byte & 0x80 != 0, self.lcdc.0 & 0x80 != 0);
        let mut res = false;
        self.lcdc.0 = byte;
        if new != lc {
            self.lcdc.1 = new;
            self.window = (0, false);
            self.t = 0;
            self.ly = 0;
            self.objects.1 = 0;
            self.ready = false;
            if new {
                self.t = 4;
                self.stat &= 0xFC;
                self.begin_scanline();
                self.mode3_end = self.calculate_mode3_end();
                self.update_stat();
                res = self.stat_req();
            } else {
                self.stat = self.stat & 0xFC;
                self.mode3_end = 0xFE;
                self.update_stat();
            }
        }
        return res;
    }

    pub fn stat_req(&mut self) -> bool {
        if self.lcdc.0 & 0x80 == 0 {
            return false;
        }
        let mode = self.stat & 0x03;
        let res;
        let sig: bool = (self.stat & 0x08 != 0 && self.ly < 144 && self.t >= self.mode3_end - 2)
            || (self.stat & 0x10 != 0 && mode == 1)
            || (self.stat & 0x20 != 0
                && !self.lcdc.1
                && ((self.ly < 144 && self.t < 80) || (self.ly == 144 && self.t < 4)))
            || (self.stat & 0x40 != 0 && self.stat & 0x04 != 0);
        res = !self.stat_irq && sig;
        self.stat_irq = sig;
        return res;
    }

    fn update_stat(&mut self) {
        if self.lcdc.0 & 0x80 == 0 {
            return;
        }
        if self.ly == self.lyc
            && !(!self.lcdc.1
                && self.lcdc.0 & 0x80 != 0
                && self.ly > 0
                && self.ly < 144
                && self.t < 4)
        {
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
        if self.lcdc.0 & 0x80 == 0 {
            return 0;
        }

        let mut res: u8 = 0;
        let mut remaining = cycles as u32;

        loop {
            let mode3_start = 82;
            let mode3_end = self.mode3_end - 1;

            let mode: u8 = if self.ly >= 144 {
                1
            } else if !self.lcdc.1 && self.t < 4 {
                0
            } else if self.t < mode3_start {
                if self.lcdc.1 { 0 } else { 2 }
            } else if self.t < mode3_end {
                3
            } else {
                0
            };

            self.stat = (self.stat & !0x03) | mode;

            self.update_stat();

            if self.stat_req() {
                res |= 0x02;
            }

            if remaining == 0 {
                break;
            }

            let next_boundary: u16 = match mode {
                0 if !self.lcdc.1 && self.t < 4 => 4,
                0 if self.lcdc.1 && self.t < mode3_start => mode3_start,
                1 if self.ly == 144 && self.t < 4 => 4,
                2 => mode3_start,
                3 if self.t < mode3_end - 2 => mode3_end - 2,
                3 => mode3_end,
                _ => 456,
            };

            let advance = remaining.min((next_boundary - self.t) as u32);

            self.t += advance as u16;
            remaining -= advance;

            if mode == 0x2 && self.t == mode3_start {
                self.select_objects();
                self.sort_objects();
            }

            if self.ly < 144 && self.t == mode3_start {
                self.mode3_end = self.calculate_mode3_end();
            }

            if mode == 0x3 && self.t == mode3_end {
                self.render_bg_scanline();
                self.render_window_scanline();
                self.render_object_scanline();
            }

            if self.t == 456 {
                self.lcdc.1 = false;
                self.t = 0;
                if self.ly == 153 {
                    self.ly = 0;
                    self.window = (0, false);
                } else {
                    self.ly += 1;
                }
                self.begin_scanline();
                self.update_stat();
                if self.ly == 144 {
                    res |= 0x01;
                    self.ready = true;
                }
            }
        }
        res
    }

    fn tile_data_address(&self, tile_id: u8) -> u16 {
        if self.lcdc.0 & 0x10 != 0 {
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
        return if self.lcdc.0 & 0x8 == 0 {
            0x9800
        } else {
            0x9C00
        };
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
        return if self.lcdc.0 & 0x40 == 0 {
            0x9800
        } else {
            0x9C00
        };
    }

    pub fn get_framebuffer(&self) -> &[[u2; SCREEN_WIDTH]; SCREEN_HEIGHT] {
        return &self.framebuffer;
    }

    pub fn take_frame_ready(&mut self) -> bool {
        let res = self.ready;
        self.ready = false;
        res
    }

    fn oam_read_word(&self, offset: usize) -> u16 {
        u16::from_le_bytes([self.oam[offset], self.oam[offset + 1]])
    }

    fn oam_write_word(&mut self, offset: usize, value: u16) {
        let bytes = value.to_le_bytes();

        self.oam[offset] = bytes[0];
        self.oam[offset + 1] = bytes[1];
    }

    fn oam_corruption_row(&self) -> Option<usize> {
        if self.lcdc.0 & 0x80 == 0 || self.stat & 0x03 != 2 || self.ly >= 144 || self.t >= 80 {
            return None;
        }

        let row = self.t as usize / 4;

        if row == 0 {
            return None;
        }

        Some(row * 8)
    }

    pub(crate) fn oam_write_corruption(&mut self, addr: u16) {
        if !(0xFE00..=0xFEFF).contains(&addr) {
            return;
        }

        let Some(row) = self.oam_corruption_row() else {
            return;
        };

        let previous = row - 8;

        let a = self.oam_read_word(row);
        let b = self.oam_read_word(previous);
        let c = self.oam_read_word(previous + 4);

        let result = ((a ^ c) & (b ^ c)) ^ c;

        self.oam_write_word(row, result);

        self.oam.copy_within(previous + 2..previous + 8, row + 2);
    }

    pub(crate) fn oam_read_corruption(&mut self, addr: u16) {
        if !(0xFE00..=0xFEFF).contains(&addr) {
            return;
        }

        let Some(row) = self.oam_corruption_row() else {
            return;
        };

        let previous = row - 8;

        let a = self.oam_read_word(row);
        let b = self.oam_read_word(previous);
        let c = self.oam_read_word(previous + 4);

        let result = b | (a & c);

        self.oam_write_word(row, result);

        self.oam.copy_within(previous + 2..previous + 8, row + 2);
    }

    pub(crate) fn oam_read_idu_corruption(&mut self, addr: u16) {
        if !(0xFE00..=0xFEFF).contains(&addr) {
            return;
        }

        let Some(row) = self.oam_corruption_row() else {
            return;
        };

        // Skip the complex corruption on the first
        // four rows and on the last row.
        if (32..152).contains(&row) {
            let previous = row - 8;
            let older = row - 16;

            let a = self.oam_read_word(older);
            let b = self.oam_read_word(previous);
            let c = self.oam_read_word(row);
            let d = self.oam_read_word(previous + 4);

            let result = (b & (a | c | d)) | (a & c & d);

            self.oam_write_word(previous, result);

            self.oam.copy_within(previous..previous + 8, row);

            self.oam.copy_within(previous..previous + 8, older);
        }

        // Normal read corruption always follows.
        self.oam_read_corruption(addr);
    }

    pub fn is_oam_writable(&self) -> bool {
        if self.lcdc.0 & 0x80 == 0 || self.ly >= 144 {
            return true;
        }

        if self.lcdc.1 {
            self.t < 82 || self.t >= self.mode3_end
        } else {
            self.t < 4 || (80..82).contains(&self.t) || self.t >= self.mode3_end
        }
    }

    pub fn is_vram_writable(&self) -> bool {
        if self.lcdc.0 & 0x80 == 0 || self.ly >= 144 {
            return true;
        }

        self.t < 82 || self.t >= self.mode3_end
    }

    fn object_penalty(&self) -> u16 {
        if self.lcdc.0 & 0x02 == 0 {
            return 0;
        }

        let mut penalty = 0;
        let mut previous_tile = None;

        for obj in &self.objects.0[..self.objects.1] {
            if obj.x >= 168 {
                continue;
            }

            let x = obj.x as u16 + self.scx as u16;
            let tile = x / 8;

            penalty += 6;

            if previous_tile != Some(tile) {
                penalty += 5u16.saturating_sub(x % 8);
            }

            previous_tile = Some(tile);
        }

        penalty
    }

    fn calculate_mode3_end(&self) -> u16 {
        254 + (self.scx & 0x07) as u16 + self.object_penalty()
    }
}

impl PixelProcessingUnit {
    fn render_bg_scanline(&mut self) {
        if self.ly as usize >= SCREEN_HEIGHT {
            return;
        }

        if self.lcdc.0 & 0x1 == 0 {
            self.framebuffer[self.ly as usize].fill(u2::new(0));
            self.bg_color_indices.fill(u2::new(0));
            return;
        }

        for i in 0..SCREEN_WIDTH {
            let pixel = self.get_tile_map_pixel(
                self.bg_tile_map_address(),
                (i as u8).wrapping_add(self.scx),
                self.ly.wrapping_add(self.scy),
            );
            self.bg_color_indices[i] = pixel;

            let color = Self::apply_palette(self.bgp, pixel);

            self.framebuffer[self.ly as usize][i] = color;
        }
    }

    fn render_window_scanline(&mut self) {
        if self.ly as usize >= SCREEN_HEIGHT
            || self.lcdc.0 & 0x1 == 0
            || self.lcdc.0 & 0x20 == 0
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
            self.bg_color_indices[i as usize] = pixel;

            let color = Self::apply_palette(self.bgp, pixel);

            self.framebuffer[self.ly as usize][i as usize] = color;
        }

        self.window.0 += 1;
    }

    fn render_object_scanline(&mut self) {
        if self.ly as usize >= SCREEN_HEIGHT || self.lcdc.0 & 0x2 == 0 {
            return;
        }

        let mut occupied = [false; SCREEN_WIDTH];

        for obj in &self.objects.0[..self.objects.1] {
            if !self.is_object_on_scanline(obj) {
                continue;
            }

            let x = obj.x as i16 - 8;
            let row = self.get_object_row(obj);
            let palette = self.object_palette(obj);

            for (i, pixel) in row.iter().enumerate() {
                let screen_x = x + i as i16;
                if screen_x < 0 || screen_x >= SCREEN_WIDTH as i16 {
                    continue;
                }
                if *pixel == u2::new(0) {
                    continue;
                }
                if occupied[screen_x as usize] {
                    continue;
                } else {
                    occupied[screen_x as usize] = true
                }

                if obj.flags & 0x80 != 0 && self.bg_color_indices[screen_x as usize] != u2::new(0) {
                    continue;
                }

                self.framebuffer[self.ly as usize][screen_x as usize] =
                    Self::apply_palette(palette, *pixel);
            }
        }
    }
}

trait OBJ {
    fn get_object(&self, index: usize) -> Object;
    fn object_height(&self) -> u8;
    fn is_object_on_scanline(&self, obj: &Object) -> bool;
    fn select_objects(&mut self);
    fn object_tile_data_address(&self, tile_id: u8) -> u16;
    fn get_object_tile_row(&self, tile_id: u8, row: u8) -> [u2; 8];
    fn get_object_row(&self, obj: &Object) -> [u2; 8];
    fn object_palette(&self, obj: &Object) -> u8;
    fn sort_objects(&mut self);
}

impl OBJ for PixelProcessingUnit {
    fn get_object(&self, index: usize) -> Object {
        let i = index * 4;
        return Object {
            y: self.oam[i],
            x: self.oam[i + 1],
            tile_id: self.oam[i + 2],
            flags: self.oam[i + 3],
        };
    }

    fn object_height(&self) -> u8 {
        return if self.lcdc.0 & 0x4 == 0 { 0x8 } else { 0x10 };
    }

    fn is_object_on_scanline(&self, obj: &Object) -> bool {
        let y = obj.y as i16 - 16;
        let ly = self.ly as i16;

        return ly >= y && ly < y + self.object_height() as i16;
    }

    fn select_objects(&mut self) {
        self.objects.1 = 0;
        for i in 0..40 {
            if self.objects.1 == 10 {
                break;
            }
            let obj = self.get_object(i);
            if self.is_object_on_scanline(&obj) {
                self.objects.0[self.objects.1] = obj;
                self.objects.1 += 1;
            }
        }
    }

    fn object_tile_data_address(&self, tile_id: u8) -> u16 {
        return 0x8000 + 0x10 * tile_id as u16;
    }

    fn get_object_tile_row(&self, tile_id: u8, row: u8) -> [u2; 8] {
        let addr: u16 = self.object_tile_data_address(tile_id) + (row as u16 * 2);
        let (low, high) = (
            self.vram[(addr - 0x8000) as usize],
            self.vram[(addr + 1 - 0x8000) as usize],
        );
        return Self::decode_tile_row(low, high);
    }

    fn get_object_row(&self, obj: &Object) -> [u2; 8] {
        let y = obj.y as i16 - 16;
        let mut row = self.ly as i16 - y;
        if obj.flags & 0x40 != 0 {
            row = self.object_height() as i16 - 1 - row;
        }
        let mut tile_id = obj.tile_id;
        if self.object_height() == 0x10 {
            tile_id &= 0xFE;
        }
        if row >= 8 {
            tile_id += 1;
            row -= 8;
        }
        let mut res = self.get_object_tile_row(tile_id, row as u8);

        if obj.flags & 0x20 != 0 {
            res.reverse();
        }

        res
    }

    fn object_palette(&self, obj: &Object) -> u8 {
        return if obj.flags & 0x10 == 0 {
            self.obp0
        } else {
            self.obp1
        };
    }

    fn sort_objects(&mut self) {
        self.objects.0[..self.objects.1].sort_by_key(|obj| obj.x);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bus/ppu.rs"]
mod tests;
