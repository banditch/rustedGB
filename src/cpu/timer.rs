use std::io::Error;

use crate::cpu::Cpu;

pub(super) trait Timer {
    fn tick(&mut self, cycles: u8) -> Result<(), Error>;
    fn read(&self, addr: u16) -> u8;
    fn write(&mut self, addr: u16, val: u8);
    fn reset(&mut self);
    fn signal(&self) -> bool;

    fn inc_tima(&mut self);
}

impl Timer for Cpu {
    fn inc_tima(&mut self) {
        if self.bus.timer.tima.1.is_some() {
            return;
        }
        if self.bus.timer.tima.0 == 0xFF {
            self.bus.timer.tima.1 = Some(0x4);
            self.bus.timer.tima.0 = 0x00;
        } else {
            self.bus.timer.tima.0 += 1
        }
    }

    fn tick(&mut self, cycles: u8) -> Result<(), Error> {
        for _ in 0..cycles {
            if let Some(delay) = self.bus.timer.tima.1 {
                if delay > 0x1 {
                    self.bus.timer.tima.1 = Some(delay - 1);
                } else {
                    self.bus.timer.tima.0 = self.bus.timer.tma;
                    self.bus.timer.tima.1 = None;
                    self.add(2);
                }
            }
            let sig = self.bus.timer.signal();
            self.bus.timer.div = self.bus.timer.div.wrapping_add(1);
            if (sig, self.bus.timer.signal()) == (true, false) {
                self.bus.timer.inc_tima();
            }
        }
    }

    fn reset(&mut self) {
        self.bus.timer.div = 0x0;
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cpu/timer.rs"]
mod timer;
