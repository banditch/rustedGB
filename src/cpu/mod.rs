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

#[cfg(test)]
mod timing_tests {
    use ux::u3;

    use super::*;

    const START: u16 = 0xC000;
    const STACK: u16 = 0xC200;

    fn execute(program: &[u8], prepare: impl FnOnce(&mut Cpu)) -> (Cpu, u8) {
        let mut cpu = Cpu::default();
        cpu.pc = START;
        for (i, byte) in program.iter().enumerate() {
            assert_eq!(cpu.bus.write_byte(START + i as u16, *byte), Some(()));
        }
        prepare(&mut cpu);
        let cycles = cpu.step().expect("instruction should execute");
        assert_eq!(cpu.t, cycles, "cpu.t must match step()");
        (cpu, cycles)
    }

    #[test]
    fn basic_instructions() {
        let cases: &[(&[u8], u8)] = &[
            (&[0x00], 4),              // NOP
            (&[0x06, 0x42], 8),        // LD B,d8
            (&[0x01, 0x34, 0x12], 12), // LD BC,d16
            (&[0x03], 8),              // INC BC
            (&[0x0B], 8),              // DEC BC
            (&[0x09], 8),              // ADD HL,BC
            (&[0x80], 4),              // ADD A,B
            (&[0xCB, 0x00], 8),        // RLC B
            (&[0xE9], 4),              // JP HL
            (&[0xF9], 8),              // LD SP,HL
            (&[0xE8, 0x01], 16),       // ADD SP,+1
            (&[0xF8, 0x01], 12),       // LD HL,SP+1
            (&[0xC3, 0x40, 0xC1], 16), // JP a16
            (&[0x18, 0x02], 12),       // JR +2
        ];
        for &(bytes, expected) in cases {
            let (_, cycles) = execute(bytes, |_| {});
            assert_eq!(cycles, expected, "opcode 0x{:02X}", bytes[0]);
        }
    }

    #[test]
    fn hl_memory_and_cb_instructions() {
        let cases: &[(&[u8], u8)] = &[
            (&[0x46], 8),        // LD B,(HL)
            (&[0x34], 12),       // INC (HL)
            (&[0xCB, 0x06], 16), // RLC (HL)
            (&[0xCB, 0x46], 12), // BIT 0,(HL)
            (&[0xCB, 0xC6], 16), // SET 0,(HL)
        ];
        for &(bytes, expected) in cases {
            let (_, cycles) = execute(bytes, |cpu| {
                cpu.reg.set_pair(u3::new(6), 0xC100); // HL
                cpu.bus.write_byte(0xC100, 0x81);
            });
            assert_eq!(cycles, expected, "opcode {:X?}", bytes);
        }
    }

    #[test]
    fn push_and_pop() {
        let (cpu, cycles) = execute(&[0xC5], |cpu| {
            // PUSH BC
            cpu.sp = STACK;
            cpu.reg.set_pair(u3::new(2), 0x1234);
        });
        assert_eq!(cycles, 16);
        assert_eq!(cpu.sp, STACK - 2);
        assert_eq!(cpu.bus.read_byte(STACK - 2), Some(0x34));
        assert_eq!(cpu.bus.read_byte(STACK - 1), Some(0x12));

        let (cpu, cycles) = execute(&[0xC1], |cpu| {
            // POP BC
            cpu.sp = STACK - 2;
            cpu.bus.write_byte(STACK - 2, 0x34);
            cpu.bus.write_byte(STACK - 1, 0x12);
        });
        assert_eq!(cycles, 12);
        assert_eq!(cpu.sp, STACK);
        assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
    }

    #[test]
    fn ret_and_reti() {
        for opcode in [0xC9, 0xD9] {
            // RET, RETI
            let (cpu, cycles) = execute(&[opcode], |cpu| {
                cpu.sp = STACK;
                cpu.bus.write_byte(STACK, 0x40);
                cpu.bus.write_byte(STACK + 1, 0xC1);
            });
            assert_eq!(cycles, 16);
            assert_eq!(cpu.pc, 0xC140);
            assert_eq!(cpu.sp, STACK + 2);
            if opcode == 0xD9 {
                assert!(cpu.ime.0, "RETI must enable IME");
            }
        }
    }

    #[test]
    fn call_and_rst() {
        let (cpu, cycles) = execute(&[0xCD, 0x40, 0xC1], |cpu| cpu.sp = STACK);
        assert_eq!(cycles, 24);
        assert_eq!(cpu.pc, 0xC140);
        assert_eq!(cpu.sp, STACK - 2);
        assert_eq!(cpu.bus.read_byte(STACK - 2), Some(0x03));
        assert_eq!(cpu.bus.read_byte(STACK - 1), Some(0xC0));

        let (cpu, cycles) = execute(&[0xC7], |cpu| cpu.sp = STACK); // RST 00h
        assert_eq!(cycles, 16);
        assert_eq!(cpu.pc, 0x0000);
        assert_eq!(cpu.sp, STACK - 2);
    }

    #[test]
    fn conditional_jr_taken_and_not_taken() {
        for (z, expected, pc) in [(true, 8, 0xC002), (false, 12, 0xC004)] {
            let (cpu, cycles) = execute(&[0x20, 0x02], |cpu| cpu.reg.flags.z = z); // JR NZ,+2
            assert_eq!(cycles, expected);
            assert_eq!(cpu.pc, pc);
        }
    }

    #[test]
    fn conditional_jp_taken_and_not_taken() {
        for (z, expected, pc) in [(true, 12, 0xC003), (false, 16, 0xC140)] {
            let (cpu, cycles) = execute(&[0xC2, 0x40, 0xC1], |cpu| cpu.reg.flags.z = z); // JP NZ,a16
            assert_eq!(cycles, expected);
            assert_eq!(cpu.pc, pc);
        }
    }

    #[test]
    fn conditional_call_taken_and_not_taken() {
        for (z, expected, pc, sp) in [(true, 12, 0xC003, STACK), (false, 24, 0xC140, STACK - 2)] {
            let (cpu, cycles) = execute(&[0xC4, 0x40, 0xC1], |cpu| {
                cpu.sp = STACK;
                cpu.reg.flags.z = z;
            }); // CALL NZ,a16
            assert_eq!(cycles, expected);
            assert_eq!(cpu.pc, pc);
            assert_eq!(cpu.sp, sp);
        }
    }

    #[test]
    fn conditional_ret_taken_and_not_taken() {
        for (z, expected, pc, sp) in [(true, 8, 0xC001, STACK), (false, 20, 0xC140, STACK + 2)] {
            let (cpu, cycles) = execute(&[0xC0], |cpu| {
                // RET NZ
                cpu.sp = STACK;
                cpu.reg.flags.z = z;
                cpu.bus.write_byte(STACK, 0x40);
                cpu.bus.write_byte(STACK + 1, 0xC1);
            });
            assert_eq!(cycles, expected);
            assert_eq!(cpu.pc, pc);
            assert_eq!(cpu.sp, sp);
        }
    }

    #[test]
    fn stop_uses_four_t_cycles_and_two_bytes() {
        let (cpu, cycles) = execute(&[0x10, 0x00], |_| {});
        assert_eq!(cycles, 4);
        assert_eq!(cpu.pc, START + 2);
        assert!(cpu.stopped);
    }

    #[test]
    fn ld_a16_sp_uses_twenty_t_cycles() {
        let (cpu, cycles) = execute(&[0x08, 0x00, 0xC1], |cpu| cpu.sp = 0x1234);
        assert_eq!(cycles, 20);
        assert_eq!(cpu.bus.read_byte(0xC100), Some(0x34));
        assert_eq!(cpu.bus.read_byte(0xC101), Some(0x12));
    }

    #[test]
    fn step_resets_cycle_counter() {
        let mut cpu = Cpu::default();
        cpu.pc = START;
        cpu.bus.write_byte(START, 0x00); // NOP
        cpu.bus.write_byte(START + 1, 0x06); // LD B,d8
        cpu.bus.write_byte(START + 2, 0x42);
        assert_eq!(cpu.step().unwrap(), 4);
        assert_eq!(cpu.t, 4);
        assert_eq!(cpu.step().unwrap(), 8);
        assert_eq!(cpu.t, 8);
    }

    #[test]
    fn interrupt_service_uses_twenty_t_cycles() {
        let mut cpu = Cpu::default();
        cpu.pc = START;
        cpu.sp = STACK;
        cpu.ime.0 = true;
        cpu.bus.write_byte(0xFFFF, 0x01); // IE: VBlank
        cpu.bus.write_byte(0xFF0F, 0x01); // IF: VBlank requested

        assert_eq!(cpu.step().unwrap(), 20);
        assert_eq!(cpu.t, 20);
        assert_eq!(cpu.pc, 0x0040);
        assert_eq!(cpu.sp, STACK - 2);
    }

    #[test]
    fn halt_entry_and_idle_cycles() {
        let mut cpu = Cpu::default();
        cpu.pc = START;
        cpu.bus.write_byte(START, 0x76); // HALT
        assert_eq!(cpu.step().unwrap(), 4);
        assert!(cpu.halted);
        assert_eq!(cpu.step().unwrap(), 4);
        assert_eq!(cpu.t, 4);
        assert_eq!(cpu.pc, START + 1);
    }
}
