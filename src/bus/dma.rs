use std::io::Error;

use crate::bus::Bus;

#[derive(Debug, Default)]
pub struct DirectMemoryAccess {
    dir: u16,
    i: usize,
    active: bool,
    t: u32,
}

pub trait DMA {
    fn tick_dma(&mut self, cycles: u16);
}

impl DMA for Bus {
    fn tick_dma(&mut self, cycles: u16) {
        if !self.dma.active {
            return;
        }

        self.dma.t += cycles as u32;

        while self.dma.t >= 8 {
            let byte: u8 = self
                .read_byte(self.dma.dir + self.dma.i as u16)
                .unwrap_or(0xFF);

            self.dma.t -= 4;
            self.ppu.oam[self.dma.i] = byte;
            self.dma.i += 1;

            if self.dma.i >= 160 {
                self.dma.active = false;
                return;
            }
        }
    }
}

impl DirectMemoryAccess {
    pub fn is_active(&self) -> bool {
        return self.active;
    }
    pub fn start(&mut self, byte: u8) {
        self.dir = (byte as u16) << 8;
        self.i = 0;
        self.t = 0;
        self.active = true;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cpu/dma.rs"]
mod tests;
