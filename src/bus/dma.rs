use crate::bus::Bus;

#[derive(Debug, Default)]
pub struct DirectMemoryAccess {
    pending: Option<u16>,
    startup_cycles: u8,
    finishing: bool,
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
        if !self.dma.active && self.dma.pending.is_none() {
            return;
        }

        for _ in 0..cycles {
            self.dma.clock_startup();

            if !self.dma.clock_transfer() {
                continue;
            }
            let byte: u8 = self
                .read_byte(self.dma.dir + self.dma.i as u16)
                .unwrap_or(0xFF);

            self.ppu.oam[self.dma.i] = byte;
            self.dma.i += 1;

            if self.dma.i >= 160 {
                self.dma.finishing = true;
            }
        }
    }
}

impl DirectMemoryAccess {
    pub fn is_active(&self) -> bool {
        return self.active;
    }

    pub fn start(&mut self, byte: u8) {
        self.pending = Some((byte as u16) << 8);
        self.startup_cycles = 8;
    }

    pub fn cpu_access_blocked(&self, addr: u16) -> bool {
        if !self.active {
            return false;
        }

        match addr {
            0xFE00..=0xFEFF => true,

            0x8000..=0x9FFF => (0x8000..=0x9FFF).contains(&self.dir),

            0x0000..=0x7FFF | 0xA000..=0xFDFF => !(0x8000..=0x9FFF).contains(&self.dir),

            _ => false,
        }
    }

    fn clock_startup(&mut self) -> bool {
        if self.pending.is_none() {
            return false;
        }

        self.startup_cycles -= 1;

        if self.startup_cycles != 0 {
            return false;
        }

        self.dir = self.pending.take().unwrap();
        self.i = 0;
        self.t = 4;
        self.active = true;
        self.finishing = false;

        true
    }

    fn clock_transfer(&mut self) -> bool {
        if !self.active {
            return false;
        }

        self.t += 1;

        if self.t < 4 {
            return false;
        }

        self.t = 0;

        if self.finishing {
            self.active = false;
            self.finishing = false;
            return false;
        }

        true
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bus/dma.rs"]
mod tests;
