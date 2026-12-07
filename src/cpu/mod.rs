use eframe::egui::Key::R;

use crate::{
    bus::{Bus, PostBootDmgBus, dma::DMA},
    cartridge::Cartridge,
    cpu::{interrupt::Interrupt, timer::Timer},
    reg::{PostBootDmg, Register},
};
use std::io::{Error, ErrorKind};
mod cb;
mod frontend_access;
mod instructor;
mod interrupt;
mod timer;

#[derive(Debug, Clone, Copy)]
enum IntAct {
    Ei,
    Di,
    None,
}

#[derive(Debug, Default)]
pub struct Cpu {
    reg: Register,
    bus: Bus,
    pc: u16,
    sp: u16,
    halted: (bool, bool),
    stopped: bool,
    ime: (bool, bool, IntAct),
    t: (u8, u8),
}

impl Default for IntAct {
    fn default() -> IntAct {
        return IntAct::None;
    }
}

impl Cpu {
    fn tick_components(&mut self, cycles: u8) {
        self.tick(cycles);
        self.bus.ifreg |= self.bus.ppu.tick(cycles as u16);
        self.bus.ifreg |= self.bus.serial.tick(cycles as u16);
        self.bus.tick_dma(cycles as u16);
        self.bus.tick_rtc(u32::from(cycles));
    }

    fn fetch(&mut self) -> Result<u8, Error> {
        let byte = self
            .read_mem(self.pc)
            .ok_or_else(|| Error::new(ErrorKind::InvalidData, "could not fetch next byte"))?;
        if self.halted.1 {
            self.halted.1 = false;
        } else {
            self.add_pc(1);
        }
        Ok(byte)
    }

    fn step(&mut self) -> Result<u8, Error> {
        if self.stopped {
            if self.bus.read_byte(0xFF00).unwrap() & 0xF == 0xF {
                return Ok(0x0);
            } else {
                self.stopped = false;
            }
        }
        let ie = self.ime.1;
        self.t = (0x0, 0x0);
        if self.handle()? {
            self.t.0 = 0x14;
        } else if self.halted.0 {
            self.t.0 = 0x4;
        } else {
            let pc = self.pc;
            let hb = self.halted.1;
            let byte = self.fetch()?;

            if self.ime.0 && !self.pending()?.is_empty() {
                self.pc = pc;
                self.halted.1 = hb;
                self.handle()?;
                self.t.0 = 0x14;
            } else {
                instructor::Instructor::decode(self, byte)?;

                match self.ime.2 {
                    IntAct::Ei => {
                        if ie {
                            self.ime.0 = true;
                        }
                        self.ime.1 = true;
                    }
                    IntAct::Di => {
                        self.ime.0 = false;
                        self.ime.1 = false;
                    }
                    IntAct::None => {
                        if ie {
                            self.ime.0 = true;
                        }
                        self.ime.1 = false;
                    }
                }
            }
        }
        let t = self.t.0;
        self.tick_components(t - self.t.1);

        if self.stopped {
            self.bus.write_byte(0xFF04, 0x00);
        }

        Ok(t)
    }

    fn read_mem(&mut self, addr: u16) -> Option<u8> {
        self.t.0 += 0x4;
        self.tick_components(self.t.0 - self.t.1);
        self.t.1 = self.t.0;
        self.bus.ppu.oam_read_corruption(addr);
        if self.bus.dma.cpu_access_blocked(addr) || self.is_ppu_access_blocked(addr) {
            Some(0xFF)
        } else {
            self.bus.read_byte(addr)
        }
    }

    fn write_mem(&mut self, addr: u16, byte: u8) -> Option<()> {
        self.t.0 += 0x4;
        self.tick_components(self.t.0 - self.t.1);
        self.t.1 = self.t.0;
        self.bus.ppu.oam_write_corruption(addr);
        if self.bus.dma.cpu_access_blocked(addr) || self.is_ppu_write_blocked(addr) {
            Some(())
        } else {
            self.bus.write_byte(addr, byte)
        }
    }

    pub(super) fn add(&mut self, bit: u8) {
        self.bus
            .write_byte(0xFF0F, self.bus.read_byte(0xFF0F).unwrap() | 0x1 << bit)
            .unwrap();
    }

    fn is_ppu_access_blocked(&self, addr: u16) -> bool {
        match addr {
            0x8000..=0x9FFF => !self.bus.ppu.is_vram_accessible(),
            0xFE00..=0xFE9F => !self.bus.ppu.is_oam_accessible(),
            _ => false,
        }
    }

    fn is_ppu_write_blocked(&self, addr: u16) -> bool {
        match addr {
            0x8000..=0x9FFF => !self.bus.ppu.is_vram_writable(),
            0xFE00..=0xFE9F => !self.bus.ppu.is_oam_writable(),
            _ => false,
        }
    }

    fn read_mem_idu(&mut self, addr: u16) -> Option<u8> {
        self.t.0 += 4;
        self.tick_components(self.t.0 - self.t.1);
        self.t.1 = self.t.0;

        self.bus.ppu.oam_read_idu_corruption(addr);

        if self.bus.dma.cpu_access_blocked(addr) || self.is_ppu_access_blocked(addr) {
            Some(0xFF)
        } else {
            self.bus.read_byte(addr)
        }
    }

    pub(super) fn post_boot_dmg(car: Cartridge) -> Cpu {
        Cpu {
            reg: Register::post(car.read_byte(0x14D).unwrap()),
            bus: Bus::post(car),
            pc: 0x0100,
            sp: 0xFFFE,
            halted: (false, false),
            stopped: false,
            ime: (false, false, IntAct::None),
            t: (0x0, 0x0),
        }
    }
}

impl Cpu {
    fn add_pc(&mut self, off: u16) {
        self.pc = self.pc.wrapping_add(off)
    }
    fn set_pc(&mut self, val: u16) {
        self.pc = val
    }

    fn inc_dec_sp(&mut self, off: u16, inc: bool) {
        if inc {
            self.sp = self.sp.wrapping_add(off)
        } else {
            self.sp = self.sp.wrapping_sub(off)
        }
    }
    fn set_sp(&mut self, val: u16) {
        self.sp = val
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cpu/cpu.rs"]
mod cpu;

#[cfg(test)]
#[path = "../../tests/unit/cpu/cpu_timing.rs"]
mod timing;

#[cfg(test)]
#[path = "../../tests/unit/cpu/cpu_ppu.rs"]
mod ppu;

#[cfg(test)]
#[path = "../../tests/unit/cpu/stop.rs"]
mod stop;
