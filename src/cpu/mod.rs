use crate::{bus::Bus, cpu::interrupt::Interrupt, reg::Register};
use std::io::{Error, ErrorKind};
mod cb;
mod instructor;
mod interrupt;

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
}

impl Default for IntAct {
    fn default() -> IntAct {
        return IntAct::None;
    }
}

impl Cpu {
    fn fetch(&mut self) -> Result<u8, Error> {
        let byte = self
            .bus
            .read_byte(self.pc)
            .ok_or_else(|| Error::new(ErrorKind::InvalidData, "could not fetch next byte"))?;
        self.add_pc(1);
        return Ok(byte);
    }
    fn step(&mut self) -> Result<(), Error> {
        let ie = self.ime.1;
        if self.handle()? || self.halted {
            return Ok(());
        }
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
mod tests {
    use super::*;
    use ::ux::*;

    #[test]
    fn test_cpu_default() {
        let cpu = Cpu::default();

        assert_eq!(cpu.pc, 0x0000);
        assert_eq!(cpu.sp, 0x0000);
        assert_eq!(cpu.reg.get_pair(ux::u3::new(0)), 0x0000);
    }

    #[test]
    fn test_set_pc() {
        let mut cpu = Cpu::default();

        cpu.set_pc(0x4000);

        assert_eq!(cpu.pc, 0x4000);
    }

    #[test]
    fn test_add_pc() {
        let mut cpu = Cpu::default();

        cpu.set_pc(0x0100);
        cpu.add_pc(3);

        assert_eq!(cpu.pc, 0x0103);
    }

    #[test]
    fn test_pc_overflow() {
        let mut cpu = Cpu::default();

        cpu.set_pc(0xFFFF);
        cpu.add_pc(1);

        assert_eq!(cpu.pc, 0x0000);
    }

    #[test]
    fn test_pc_wrapping_multiple_bytes() {
        let mut cpu = Cpu::default();

        cpu.set_pc(0xFFFE);
        cpu.add_pc(3);

        assert_eq!(cpu.pc, 0x0001);
    }

    #[test]
    fn test_set_sp() {
        let mut cpu = Cpu::default();

        cpu.set_sp(0xFFFE);

        assert_eq!(cpu.sp, 0xFFFE);
    }

    #[test]
    fn test_sp_increment() {
        let mut cpu = Cpu::default();

        cpu.set_sp(0xFFFC);
        cpu.inc_dec_sp(2, true);

        assert_eq!(cpu.sp, 0xFFFE);
    }

    #[test]
    fn test_sp_decrement() {
        let mut cpu = Cpu::default();

        cpu.set_sp(0xFFFE);
        cpu.inc_dec_sp(2, false);

        assert_eq!(cpu.sp, 0xFFFC);
    }

    #[test]
    fn test_sp_overflow() {
        let mut cpu = Cpu::default();

        cpu.set_sp(0xFFFF);
        cpu.inc_dec_sp(1, true);

        assert_eq!(cpu.sp, 0x0000);
    }

    #[test]
    fn test_sp_underflow() {
        let mut cpu = Cpu::default();

        cpu.set_sp(0x0000);
        cpu.inc_dec_sp(1, false);

        assert_eq!(cpu.sp, 0xFFFF);
    }

    #[test]
    fn test_sp_wrapping_multiple_bytes() {
        let mut cpu = Cpu::default();

        cpu.set_sp(0x0001);
        cpu.inc_dec_sp(3, false);

        assert_eq!(cpu.sp, 0xFFFE);
    }

    #[test]
    fn test_pc_sp_independence() {
        let mut cpu = Cpu::default();

        cpu.set_pc(0x1234);
        cpu.set_sp(0xFFFE);

        cpu.add_pc(2);

        assert_eq!(cpu.pc, 0x1236);
        assert_eq!(cpu.sp, 0xFFFE);

        cpu.inc_dec_sp(2, false);

        assert_eq!(cpu.pc, 0x1236);
        assert_eq!(cpu.sp, 0xFFFC);
    }

    #[test]
    fn test_fetch_byte() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xC000, 0x42);
        cpu.set_pc(0xC000);

        assert_eq!(cpu.fetch().unwrap(), 0x42);
        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_fetch_consecutive_bytes() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xC000, 0x12);
        cpu.bus.write_byte(0xC001, 0x34);
        cpu.bus.write_byte(0xC002, 0x56);

        cpu.set_pc(0xC000);

        assert_eq!(cpu.fetch().unwrap(), 0x12);
        assert_eq!(cpu.pc, 0xC001);

        assert_eq!(cpu.fetch().unwrap(), 0x34);
        assert_eq!(cpu.pc, 0xC002);

        assert_eq!(cpu.fetch().unwrap(), 0x56);
        assert_eq!(cpu.pc, 0xC003);
    }

    #[test]
    fn test_fetch_unsupported_address() {
        let mut cpu = Cpu::default();

        // VRAM is not implemented yet.
        cpu.set_pc(0x8000);

        assert_eq!(cpu.fetch().unwrap_err().kind(), ErrorKind::InvalidData);

        // PC must not change when fetching fails.
        assert_eq!(cpu.pc, 0x8000);
    }

    #[test]
    fn test_fetch_wram_echo() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xC123, 0xAB);
        cpu.set_pc(0xE123);

        // Echo RAM mirrors WRAM.
        assert_eq!(cpu.fetch().unwrap(), 0xAB);
        assert_eq!(cpu.pc, 0xE124);
    }

    #[test]
    fn test_fetch_across_memory_regions() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xDFFF, 0xAA);
        cpu.bus.write_byte(0xC000, 0xBB);

        cpu.set_pc(0xDFFF);

        assert_eq!(cpu.fetch().unwrap(), 0xAA);
        assert_eq!(cpu.pc, 0xE000);

        // E000 is the echo of C000.
        assert_eq!(cpu.fetch().unwrap(), 0xBB);
        assert_eq!(cpu.pc, 0xE001);
    }

    #[test]
    fn test_fetch_hram_boundary() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xFFFE;

        cpu.bus.write_byte(0xFFFE, 0x42);
        cpu.bus.write_byte(0xFFFF, 0xA5);

        assert_eq!(cpu.fetch().unwrap(), 0x42);
        assert_eq!(cpu.pc, 0xFFFF);

        assert_eq!(cpu.fetch().unwrap(), 0xA5);
        assert_eq!(cpu.pc, 0x0000);
    }

    #[test]
    fn test_step_ld_b_c() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0x41); // LD B,C

        cpu.reg.set_reg(u3::new(2), 0x11); // B
        cpu.reg.set_reg(u3::new(3), 0x42); // C
        cpu.reg.set_reg(u3::new(1), 0xB0); // F

        assert!(cpu.step().is_ok());

        assert_eq!(cpu.reg.get_reg(u3::new(2)), 0x42);
        assert_eq!(cpu.reg.get_reg(u3::new(3)), 0x42);
        assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_step_ld_b_hl() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0x46); // LD B,(HL)

        cpu.reg.set_pair(u3::new(6), 0xC100);
        cpu.reg.set_reg(u3::new(1), 0xB0);
        cpu.bus.write_byte(0xC100, 0xAB);

        assert!(cpu.step().is_ok());

        assert_eq!(cpu.reg.get_reg(u3::new(2)), 0xAB);
        assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC100);
        assert_eq!(cpu.bus.read_byte(0xC100), Some(0xAB));
        assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_step_ld_hl_b() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0x70); // LD (HL),B

        cpu.reg.set_pair(u3::new(6), 0xC100);
        cpu.reg.set_reg(u3::new(2), 0xAB);
        cpu.reg.set_reg(u3::new(1), 0xB0);
        cpu.bus.write_byte(0xC100, 0x22);

        assert!(cpu.step().is_ok());

        assert_eq!(cpu.bus.read_byte(0xC100), Some(0xAB));
        assert_eq!(cpu.reg.get_reg(u3::new(2)), 0xAB);
        assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC100);
        assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_step_ld_a_a() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0x7F); // LD A,A

        cpu.reg.set_reg(u3::new(0), 0x55);
        cpu.reg.set_reg(u3::new(1), 0xB0);

        assert!(cpu.step().is_ok());

        assert_eq!(cpu.reg.get_reg(u3::new(0)), 0x55);
        assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_step_halt_not_ld() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0x76); // HALT

        // Use a valid HL memory address so an accidental
        // LD (HL),(HL) implementation would succeed.
        cpu.reg.set_pair(u3::new(6), 0xC100);
        cpu.bus.write_byte(0xC100, 0x42);

        cpu.step();
        assert!(cpu.halted);

        // It must not behave as LD (HL),(HL).
        assert_eq!(cpu.bus.read_byte(0xC100), Some(0x42));
        assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC100);
        assert_eq!(cpu.pc, 0xC001);
    }
    #[test]
    fn test_step_services_interrupt_without_decoding_vector() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC123;
        cpu.sp = 0xD000;
        cpu.ime.0 = true;

        assert_eq!(cpu.bus.write_byte(0xC123, 0x00), Some(())); // NOP; must not run.
        assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
        assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

        assert!(cpu.step().is_ok());

        // The interrupt service occupies this step; nothing at 0x0040 is decoded.
        assert_eq!(cpu.pc, 0x0040);
        assert_eq!(cpu.sp, 0xCFFE);
        assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x23));
        assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC1));
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0));
        assert!(!cpu.ime.0);
    }

    #[test]
    fn test_step_halt_waits_without_pending_interrupts() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        cpu.sp = 0xD000;
        cpu.halted = true;
        assert_eq!(cpu.bus.write_byte(0xC000, 0x00), Some(()));

        assert!(cpu.step().is_ok());

        assert!(cpu.halted);
        assert_eq!(cpu.pc, 0xC000);
        assert_eq!(cpu.sp, 0xD000);
    }

    #[test]
    fn test_step_halt_wakes_with_ime_disabled() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        cpu.sp = 0xD000;
        cpu.halted = true;
        cpu.ime.0 = false;
        assert_eq!(cpu.bus.write_byte(0xC000, 0x00), Some(())); // NOP
        assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0100), Some(()));
        assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0100), Some(()));

        assert!(cpu.step().is_ok());

        assert!(!cpu.halted);
        assert_eq!(cpu.pc, 0xC001); // Continues without servicing Timer.
        assert_eq!(cpu.sp, 0xD000);
        assert!(!cpu.ime.0);
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0000_0100));
    }

    #[test]
    fn test_step_halt_services_interrupt_with_ime_enabled() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        cpu.sp = 0xD000;
        cpu.halted = true;
        cpu.ime.0 = true;
        assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0100), Some(()));
        assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0100), Some(()));

        assert!(cpu.step().is_ok());

        assert_eq!(cpu.pc, 0x0050); // Timer vector
        assert_eq!(cpu.sp, 0xCFFE);
        assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x00));
        assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC0));
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0));
        assert!(!cpu.halted);
        assert!(!cpu.ime.0);
    }

    #[test]
    fn test_step_ei_delay_with_interrupt_already_pending() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        cpu.sp = 0xD000;
        cpu.ime.0 = false;
        assert_eq!(cpu.bus.write_byte(0xC000, 0xFB), Some(())); // EI
        assert_eq!(cpu.bus.write_byte(0xC001, 0x00), Some(())); // NOP
        assert_eq!(cpu.bus.write_byte(0xC002, 0x00), Some(())); // NOP: must not execute on service step
        assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
        assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

        assert!(cpu.step().is_ok()); // EI: scheduling only
        assert_eq!(cpu.pc, 0xC001);
        assert!(!cpu.ime.0);
        assert!(cpu.ime.1);
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(1));

        assert!(cpu.step().is_ok()); // NOP: completes EI delay
        assert_eq!(cpu.pc, 0xC002);
        assert!(cpu.ime.0);
        assert!(!cpu.ime.1);
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(1));

        assert!(cpu.step().is_ok()); // Interrupt service, no NOP at 0xC002
        assert_eq!(cpu.pc, 0x0040);
        assert_eq!(cpu.sp, 0xCFFE);
        assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x02));
        assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC0));
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0));
        assert!(!cpu.ime.0);
    }

    #[test]
    fn test_step_di_cancels_delayed_ei_with_pending_interrupt() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        cpu.sp = 0xD000;
        assert_eq!(cpu.bus.write_byte(0xC000, 0xFB), Some(())); // EI
        assert_eq!(cpu.bus.write_byte(0xC001, 0xF3), Some(())); // DI
        assert_eq!(cpu.bus.write_byte(0xC002, 0x00), Some(())); // NOP
        assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
        assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

        assert!(cpu.step().is_ok()); // EI
        assert!(!cpu.ime.0);
        assert!(cpu.ime.1);

        assert!(cpu.step().is_ok()); // DI
        assert_eq!(cpu.pc, 0xC002);
        assert!(!cpu.ime.0);
        assert!(!cpu.ime.1);

        assert!(cpu.step().is_ok()); // NOP, no interrupt service
        assert_eq!(cpu.pc, 0xC003);
        assert_eq!(cpu.sp, 0xD000);
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(1));
    }

    #[test]
    fn test_step_propagates_interrupt_stack_error() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC123;
        cpu.sp = 0xFE01; // First push write targets unsupported OAM at 0xFE00.
        cpu.ime.0 = true;
        assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
        assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

        assert_eq!(cpu.step().unwrap_err().kind(), ErrorKind::Unsupported);
        assert_eq!(cpu.pc, 0xC123);
        assert_eq!(cpu.sp, 0xFE00);
        assert!(!cpu.ime.0);
    }

    #[test]
    fn test_step_halt_instruction_stops_following_fetch() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        assert_eq!(cpu.bus.write_byte(0xC000, 0x76), Some(())); // HALT
        assert_eq!(cpu.bus.write_byte(0xC001, 0x00), Some(())); // NOP

        assert!(cpu.step().is_ok());
        assert_eq!(cpu.pc, 0xC001);
        assert!(cpu.halted);

        assert!(cpu.step().is_ok());
        assert_eq!(cpu.pc, 0xC001);
        assert!(cpu.halted);
    }
}
