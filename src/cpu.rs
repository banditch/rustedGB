use crate::{bus::Bus, reg::Register};

#[derive(Debug, Default)]
struct Cpu {
    reg: Register,
    bus: Bus,
    pc: u16,
    sp: u16,
}

impl Cpu {
    fn fetch(&mut self) -> Option<u8> {
        let byte = self.bus.read_byte(self.pc)?;
        self.add_pc(1);
        return Some(byte);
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

        assert_eq!(cpu.fetch(), Some(0x42));
        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_fetch_consecutive_bytes() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xC000, 0x12);
        cpu.bus.write_byte(0xC001, 0x34);
        cpu.bus.write_byte(0xC002, 0x56);

        cpu.set_pc(0xC000);

        assert_eq!(cpu.fetch(), Some(0x12));
        assert_eq!(cpu.pc, 0xC001);

        assert_eq!(cpu.fetch(), Some(0x34));
        assert_eq!(cpu.pc, 0xC002);

        assert_eq!(cpu.fetch(), Some(0x56));
        assert_eq!(cpu.pc, 0xC003);
    }

    #[test]
    fn test_fetch_unsupported_address() {
        let mut cpu = Cpu::default();

        // VRAM is not implemented yet.
        cpu.set_pc(0x8000);

        assert_eq!(cpu.fetch(), None);

        // PC must not change if the fetch fails.
        assert_eq!(cpu.pc, 0x8000);
    }

    #[test]
    fn test_fetch_wram_echo() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xC123, 0xAB);
        cpu.set_pc(0xE123);

        // Echo RAM mirrors WRAM.
        assert_eq!(cpu.fetch(), Some(0xAB));
        assert_eq!(cpu.pc, 0xE124);
    }

    #[test]
    fn test_fetch_across_memory_regions() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xDFFF, 0xAA);
        cpu.bus.write_byte(0xC000, 0xBB);

        cpu.set_pc(0xDFFF);

        assert_eq!(cpu.fetch(), Some(0xAA));
        assert_eq!(cpu.pc, 0xE000);

        // E000 is the echo of C000.
        assert_eq!(cpu.fetch(), Some(0xBB));
        assert_eq!(cpu.pc, 0xE001);
    }

    #[test]
    fn test_fetch_hram_boundary() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xFFFE, 0x77);
        cpu.set_pc(0xFFFE);

        assert_eq!(cpu.fetch(), Some(0x77));
        assert_eq!(cpu.pc, 0xFFFF);

        // Interrupt Enable register is not implemented yet.
        assert_eq!(cpu.fetch(), None);
        assert_eq!(cpu.pc, 0xFFFF);
    }
}
