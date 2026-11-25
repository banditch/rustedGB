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
                    self.add(2)?;
                }
            }
            let sig = self.signal();
            self.bus.timer.div = self.bus.timer.div.wrapping_add(1);
            if (sig, self.signal()) == (true, false) {
                self.inc_tima();
            }
        }
        Ok(())
    }

    fn read(&self, addr: u16) -> u8 {
        match addr {
            0xFF04 => (self.bus.timer.div >> 8) as u8,
            0xFF05 => self.bus.timer.tima.0,
            0xFF06 => self.bus.timer.tma,
            0xFF07 => self.bus.timer.tac | 0xF8,
            _ => unreachable!(),
        }
    }

    fn write(&mut self, addr: u16, val: u8) {
        fn div(cpu: &mut Cpu) {
            let sig = cpu.signal();
            cpu.bus.timer.div = 0x0;
            if (sig, cpu.signal()) == (true, false) {
                cpu.inc_tima();
            }
        }

        fn tac(cpu: &mut Cpu, val: u8) {
            let sig = cpu.signal();
            cpu.bus.timer.tac = val & 0x07;
            if (sig, cpu.signal()) == (true, false) {
                cpu.inc_tima();
            }
        }

        match addr {
            0xFF04 => div(self),
            0xFF05 => self.bus.timer.tima = (val, None),
            0xFF06 => self.bus.timer.tma = val,
            0xFF07 => tac(self, val),
            _ => unreachable!(),
        }
    }

    fn reset(&mut self) {
        self.bus.timer.div = 0x0;
    }

    fn signal(&self) -> bool {
        if (self.bus.timer.tac >> 2) & 0x1 == 0 {
            false
        } else {
            let obs = self.bus.timer.tac & 0x3;
            match obs {
                0b00 => (self.bus.timer.div >> 9) & 0x1 != 0,
                0b01 => (self.bus.timer.div >> 3) & 0x1 != 0,
                0b10 => (self.bus.timer.div >> 5) & 0x1 != 0,
                0b11 => (self.bus.timer.div >> 7) & 0x1 != 0,
                _ => unreachable!(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tima_read_write() {
        let mut cpu = Cpu::default();

        assert_eq!(cpu.read(0xFF05), 0x00);

        cpu.write(0xFF05, 0x42);
        assert_eq!(cpu.read(0xFF05), 0x42);

        cpu.write(0xFF05, 0xFF);
        assert_eq!(cpu.read(0xFF05), 0xFF);
    }

    #[test]
    fn test_tma_read_write() {
        let mut cpu = Cpu::default();

        assert_eq!(cpu.read(0xFF06), 0x00);

        cpu.write(0xFF06, 0xAB);
        assert_eq!(cpu.read(0xFF06), 0xAB);

        cpu.write(0xFF06, 0x00);
        assert_eq!(cpu.read(0xFF06), 0x00);
    }

    #[test]
    fn test_div_write_resets_counter() {
        let mut cpu = Cpu::default();

        cpu.tick(200);
        cpu.tick(100);
        assert_eq!(cpu.read(0xFF04), 0x01);

        // The written value must be ignored.
        cpu.write(0xFF04, 0xAB);
        assert_eq!(cpu.read(0xFF04), 0x00);

        // The entire 16-bit divider must be reset.
        cpu.tick(255);
        assert_eq!(cpu.read(0xFF04), 0x00);

        cpu.tick(1);
        assert_eq!(cpu.read(0xFF04), 0x01);

        cpu.write(0xFF04, 0x00);
        assert_eq!(cpu.read(0xFF04), 0x00);
    }

    #[test]
    fn test_tac_read_write_mask() {
        let mut cpu = Cpu::default();

        // Unused bits must read as 1.
        assert_eq!(cpu.read(0xFF07), 0xF8);

        cpu.write(0xFF07, 0xFF);
        assert_eq!(cpu.read(0xFF07), 0xFF);

        // Only bits 0-2 are writable.
        cpu.write(0xFF07, 0xF8);
        assert_eq!(cpu.read(0xFF07), 0xF8);

        cpu.write(0xFF07, 0x05);
        assert_eq!(cpu.read(0xFF07), 0xFD);
    }

    #[test]
    fn test_tac_enable_disable_and_frequency() {
        let mut cpu = Cpu::default();

        // Enable timer, frequency selection 01.
        cpu.write(0xFF07, 0x05);
        assert_eq!(cpu.read(0xFF07), 0xFD);

        // Change frequency while keeping the timer enabled.
        cpu.write(0xFF07, 0x07);
        assert_eq!(cpu.read(0xFF07), 0xFF);

        // Disable timer and clear frequency selection.
        cpu.write(0xFF07, 0x00);
        assert_eq!(cpu.read(0xFF07), 0xF8);
    }

    #[test]
    fn test_timer_disabled() {
        let mut cpu = Cpu::default();

        cpu.write(0xFF05, 0x10);

        cpu.tick(255).unwrap();
        cpu.tick(255).unwrap();

        assert_eq!(cpu.read(0xFF05), 0x10);
        assert_eq!(cpu.read(0xFF04), 0x01);
    }

    #[test]
    fn test_timer_all_frequencies() {
        let cases: [(u8, u16); 4] = [(0b00, 1024), (0b01, 16), (0b10, 64), (0b11, 256)];

        for (frequency, period) in cases {
            let mut cpu = Cpu::default();

            cpu.write(0xFF07, 0x04 | frequency);

            for _ in 0..(period - 1) {
                cpu.tick(1).unwrap();
            }

            assert_eq!(
                cpu.read(0xFF05),
                0,
                "TIMA incremented too early for frequency {frequency:02b}"
            );

            cpu.tick(1).unwrap();

            assert_eq!(
                cpu.read(0xFF05),
                1,
                "Incorrect TIMA frequency {frequency:02b}"
            );

            for _ in 0..period {
                cpu.tick(1).unwrap();
            }

            assert_eq!(cpu.read(0xFF05), 2);
        }
    }

    #[test]
    fn test_timer_multiple_falling_edges() {
        let mut cpu = Cpu::default();

        cpu.write(0xFF07, 0x05);

        cpu.tick(32).unwrap();
        assert_eq!(cpu.read(0xFF05), 2);

        cpu.tick(48).unwrap();
        assert_eq!(cpu.read(0xFF05), 5);
    }

    #[test]
    fn test_div_write_triggers_falling_edge() {
        let mut cpu = Cpu::default();

        cpu.write(0xFF07, 0x05);

        cpu.tick(8).unwrap();
        assert_eq!(cpu.read(0xFF05), 0);

        // Resetting DIV while the selected bit is high
        // generates a falling edge.
        cpu.write(0xFF04, 0xAB);

        assert_eq!(cpu.read(0xFF04), 0);
        assert_eq!(cpu.read(0xFF05), 1);

        // Resetting DIV again does not generate another edge.
        cpu.write(0xFF04, 0x00);
        assert_eq!(cpu.read(0xFF05), 1);
    }

    #[test]
    fn test_tac_write_triggers_falling_edge() {
        let mut cpu = Cpu::default();

        cpu.tick(8).unwrap();

        // Enable timer with bit 3 selected.
        cpu.write(0xFF07, 0x05);
        assert_eq!(cpu.read(0xFF05), 0);

        // Disabling the timer creates a falling edge.
        cpu.write(0xFF07, 0x00);
        assert_eq!(cpu.read(0xFF05), 1);

        // No additional edge when already disabled.
        cpu.write(0xFF07, 0x00);
        assert_eq!(cpu.read(0xFF05), 1);

        // Changing from a high selected bit to a low one
        // also creates a falling edge.
        cpu.write(0xFF07, 0x05);
        cpu.write(0xFF07, 0x06);
        assert_eq!(cpu.read(0xFF05), 2);
    }

    #[test]
    fn test_tima_overflow_reload_and_interrupt() {
        let mut cpu = Cpu::default();

        cpu.write(0xFF05, 0xFF);
        cpu.write(0xFF06, 0x42);
        cpu.write(0xFF07, 0x05);

        // Preserve an existing VBlank interrupt request.
        cpu.bus.write_byte(0xFF0F, 0x01).unwrap();

        cpu.tick(16).unwrap();

        assert_eq!(cpu.read(0xFF05), 0x00);
        assert_eq!(cpu.bus.timer.tima.1, Some(4));
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0x01));

        cpu.tick(3).unwrap();

        assert_eq!(cpu.read(0xFF05), 0x00);
        assert_eq!(cpu.bus.timer.tima.1, Some(1));
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0x01));

        // Reload and request Timer interrupt on the fourth cycle.
        cpu.tick(1).unwrap();

        assert_eq!(cpu.read(0xFF05), 0x42);
        assert_eq!(cpu.bus.timer.tima.1, None);
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0x05));

        // The interrupt must not be requested repeatedly.
        cpu.bus.write_byte(0xFF0F, 0x00).unwrap();
        cpu.tick(1).unwrap();

        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0x00));
    }

    #[test]
    fn test_tima_write_cancels_pending_reload() {
        let mut cpu = Cpu::default();

        cpu.write(0xFF05, 0xFF);
        cpu.write(0xFF06, 0x80);
        cpu.write(0xFF07, 0x05);

        cpu.tick(16).unwrap();

        assert_eq!(cpu.bus.timer.tima.1, Some(4));

        cpu.tick(2).unwrap();
        assert_eq!(cpu.bus.timer.tima.1, Some(2));

        // Writing TIMA cancels the pending reload.
        cpu.write(0xFF05, 0x33);

        assert_eq!(cpu.read(0xFF05), 0x33);
        assert_eq!(cpu.bus.timer.tima.1, None);

        cpu.tick(2).unwrap();

        assert_eq!(cpu.read(0xFF05), 0x33);
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0x00));

        // Normal timer increments resume.
        cpu.tick(12).unwrap();

        assert_eq!(cpu.read(0xFF05), 0x34);
    }

    #[test]
    fn test_tma_write_during_pending_reload() {
        let mut cpu = Cpu::default();

        cpu.write(0xFF05, 0xFF);
        cpu.write(0xFF06, 0x42);
        cpu.write(0xFF07, 0x05);

        cpu.tick(16).unwrap();
        cpu.tick(2).unwrap();

        // The pending reload must use the latest TMA value.
        cpu.write(0xFF06, 0x99);

        cpu.tick(2).unwrap();

        assert_eq!(cpu.read(0xFF05), 0x99);
        assert_eq!(cpu.bus.timer.tima.1, None);
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0x04));
    }
}
