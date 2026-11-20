use crate::{bus::Bus, reg::Register};

#[derive(Debug, Default)]
struct Cpu {
    reg: Register,
    bus: Bus,
    pc: u16,
    sp: u16,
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
}
