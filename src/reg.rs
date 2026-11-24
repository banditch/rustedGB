use ux::*;
/// Stores the Game Boy CPU's eight 8-bit registers.
/// # Register layout
/// | Index | Register | Description |
/// |-------|----------|-------------|
/// | 0 | A | Accumulator |
/// | 1 | F | CPU flags |
/// | 2 | B | General-purpose |
/// | 3 | C | General-purpose |
/// | 4 | D | General-purpose |
/// | 5 | E | General-purpose |
/// | 6 | H | General-purpose |
/// | 7 | L | General-purpose |
///
/// # Methods
/// get_reg(u3) -> u8
/// get_pair(u3) -> u16
/// set_reg(u3, u8)
/// get_pair(u3, u16)
///
#[derive(Debug, Default)]
pub struct Flags {
    pub z: bool,
    pub n: bool,
    pub h: bool,
    pub c: bool,
}

#[derive(Debug, Default)]
pub struct Register {
    reg: [u8; 8],
    pub flags: Flags,
}

impl Register {
    pub fn get_reg(&self, idx: u3) -> u8 {
        self.reg[usize::from(u8::from(idx))]
    }
    pub fn get_pair(&self, mut idx: u3) -> u16 {
        if u8::from(idx) % 2 != 0 {
            idx = idx - u3::new(1);
        }
        return (self.get_reg(idx) as u16) << 8 | self.get_reg(idx + u3::new(1)) as u16;
    }

    pub fn set_reg(&mut self, idx: u3, val: u8) {
        if idx == u3::new(1) {
            self.reg[usize::from(u8::from(idx))] = val & 0xF0
        } else {
            self.reg[usize::from(u8::from(idx))] = val
        }
    }
    pub fn set_pair(&mut self, mut idx: u3, val: u16) {
        if u8::from(idx) % 2 != 0 {
            idx = idx - u3::new(1);
        }
        self.set_reg(idx, (val >> 8) as u8);
        self.set_reg(idx + u3::new(1), (val & 0x00FF) as u8);
    }

    pub fn update_flags(&mut self) {
        let f = self.get_reg(u3::new(1));
        self.flags.z = f & 0b10000000 != 0;
        self.flags.n = f & 0b01000000 != 0;
        self.flags.h = f & 0b00100000 != 0;
        self.flags.c = f & 0b00010000 != 0;
    }

    pub fn update_flag_reg(&mut self) {
        let mut byte = (self.flags.z as u8) << 7;
        byte |= (self.flags.n as u8) << 6;
        byte |= (self.flags.h as u8) << 5;
        byte |= (self.flags.c as u8) << 4;
        self.set_reg(u3::new(1), byte);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_registers() {
        let regs = Register::default();

        for i in 0..8 {
            assert_eq!(regs.get_reg(u3::new(i)), 0);
        }
    }

    #[test]
    fn test_set_get_reg() {
        let mut regs = Register::default();

        regs.set_reg(u3::new(2), 0xAB);

        assert_eq!(regs.get_reg(u3::new(2)), 0xAB);
    }

    #[test]
    fn test_set_get_pair() {
        let mut regs = Register::default();

        regs.set_pair(u3::new(2), 0xABCD);

        assert_eq!(regs.get_reg(u3::new(2)), 0xAB);
        assert_eq!(regs.get_reg(u3::new(3)), 0xCD);
        assert_eq!(regs.get_pair(u3::new(2)), 0xABCD);
    }

    #[test]
    fn test_odd_pair_index() {
        let mut regs = Register::default();

        regs.set_pair(u3::new(3), 0x1234);

        assert_eq!(regs.get_pair(u3::new(2)), 0x1234);
        assert_eq!(regs.get_pair(u3::new(3)), 0x1234);
    }

    #[test]
    fn test_last_pair() {
        let mut regs = Register::default();

        regs.set_pair(u3::new(6), 0xBEEF);

        assert_eq!(regs.get_reg(u3::new(6)), 0xBE);
        assert_eq!(regs.get_reg(u3::new(7)), 0xEF);
        assert_eq!(regs.get_pair(u3::new(7)), 0xBEEF);
    }

    #[test]
    fn test_pair_isolation() {
        let mut regs = Register::default();

        regs.set_pair(u3::new(2), 0xABCD);
        regs.set_pair(u3::new(4), 0x1234);

        assert_eq!(regs.get_pair(u3::new(2)), 0xABCD);
        assert_eq!(regs.get_pair(u3::new(4)), 0x1234);
        assert_eq!(regs.get_pair(u3::new(6)), 0x0000);
    }

    #[test]
    fn test_f_masking() {
        let mut regs = Register::default();

        regs.set_reg(u3::new(1), 0xFF);

        assert_eq!(regs.get_reg(u3::new(1)), 0xF0);
    }

    #[test]
    fn test_af_masking() {
        let mut regs = Register::default();

        regs.set_pair(u3::new(0), 0x12FF);

        assert_eq!(regs.get_reg(u3::new(0)), 0x12);
        assert_eq!(regs.get_reg(u3::new(1)), 0xF0);
        assert_eq!(regs.get_pair(u3::new(0)), 0x12F0);
    }

    #[test]
    fn test_pair_reflects_individual_changes() {
        let mut regs = Register::default();

        regs.set_pair(u3::new(6), 0x1234);
        regs.set_reg(u3::new(6), 0xAB);

        assert_eq!(regs.get_pair(u3::new(6)), 0xAB34);
    }
}
