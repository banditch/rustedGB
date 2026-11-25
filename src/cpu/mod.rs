use crate::{bus::Bus, cpu::interrupt::Interrupt, reg::Register};
use std::io::{Error, ErrorKind};
mod cb;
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
    halted: bool,
    stopped: bool,
    ime: (bool, bool, IntAct),
    t: u8,
}

impl Default for IntAct {
    fn default() -> IntAct {
        return IntAct::None;
    }
}

impl Cpu {
    fn fetch(&mut self) -> Result<u8, Error> {
        let byte = self
            .read_mem(self.pc)
            .ok_or_else(|| Error::new(ErrorKind::InvalidData, "could not fetch next byte"))?;
        self.add_pc(1);
        Ok(byte)
    }

    fn step(&mut self) -> Result<u8, Error> {
        let ie = self.ime.1;
        self.t = 0x0;
        if self.handle()? {
            self.t = 0x14;
        } else if self.halted {
            self.t = 0x4;
        } else {
            instructor::Instructor::decode(self)?;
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
        Ok(self.t)
    }

    fn read_mem(&mut self, addr: u16) -> Option<u8> {
        let byte = self.bus.read_byte(addr);
        if byte.is_none() {
            return None;
        }
        self.t += 0x4;
        byte
    }

    fn write_mem(&mut self, addr: u16, byte: u8) -> Option<()> {
        let res = self.bus.write_byte(addr, byte);
        if res.is_none() {
            return None;
        }
        self.t += 0x4;
        Some(())
    }

    pub(super) fn add(&mut self, bit: u8) -> Result<(), Error> {
        self.bus
            .write_byte(
                0xFF0F,
                self.bus
                    .read_byte(0xFF0F)
                    .ok_or(Error::new(ErrorKind::Unsupported, "invalid addr"))?
                    | 0x1 << bit,
            )
            .ok_or(Error::new(ErrorKind::Unsupported, "invalid addr"))?;
        Ok(())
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
mod timing_tests;
