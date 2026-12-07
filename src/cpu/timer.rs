use crate::cpu::Cpu;

pub(super) trait Timer {
    fn tick(&mut self, cycles: u8);
    fn reset(&mut self);
}

impl Timer for Cpu {
    fn tick(&mut self, cycles: u8) {
        for _ in 0..cycles {
            self.bus.timer.tima.2 = false;
            if let Some(delay) = self.bus.timer.tima.1 {
                if delay > 0x1 {
                    self.bus.timer.tima.1 = Some(delay - 1);
                } else {
                    self.bus.timer.tima.0 = self.bus.timer.tma;
                    self.bus.timer.tima.1 = None;
                    self.bus.timer.tima.2 = true;
                    self.add(2);
                }
            }
            let sig = self.bus.timer.signal();
            let old_div = self.bus.timer.div;
            self.bus.timer.div = old_div.wrapping_add(1);
            self.bus.apu.tick(1);
            self.bus.apu.div_transition(old_div, self.bus.timer.div);
            if (sig, self.bus.timer.signal()) == (true, false) {
                self.bus.timer.inc_tima();
            }
        }
    }

    fn reset(&mut self) {
        self.bus.write_byte(0xFF04, 0x00);
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bus/timer.rs"]
mod timer;
