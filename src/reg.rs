use ux::*;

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

pub trait PostBootDmg {
    fn post(sum: u8) -> Register;
}

impl PostBootDmg for Register {
    fn post(sum: u8) -> Register {
        Register {
            reg: [
                0x01,
                if sum == 0 { 0x80 } else { 0xB0 },
                0x00,
                0x13,
                0x00,
                0xD8,
                0x01,
                0x4D,
            ],
            flags: Flags {
                z: true,
                n: false,
                h: sum != 0x0,
                c: sum != 0x0,
            },
        }
    }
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
#[path = "../tests/unit/cpu/reg.rs"]
mod reg;
