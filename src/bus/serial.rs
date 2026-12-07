use crate::bus::PostBootDmg;

#[derive(Debug, Default)]
pub struct Serial {
    sb: u8,
    sc: u8,
    cycles: u16,
    bits: u8,
    outgoing: u8,
    output: Vec<u8>,
}

impl PostBootDmg for Serial {
    fn post() -> Self {
        Serial::default()
    }
}

impl Serial {
    pub fn read_byte(&self, addr: u16) -> Option<u8> {
        match addr {
            0xFF01 => Some(self.sb),
            0xFF02 => Some(self.sc | 0x7E),
            _ => None,
        }
    }

    pub fn write_byte(&mut self, addr: u16, byte: u8) -> Option<()> {
        match addr {
            0xFF01 => Some(self.sb = byte),
            0xFF02 => {
                (self.cycles, self.bits, self.outgoing) = (0x0, 0x0, 0x0);
                Some(self.sc = byte & 0x81)
            }
            _ => None,
        }
    }

    pub fn tick(&mut self, cycles: u16) -> u8 {
        if self.sc & 0x81 != 0x81 {
            return 0x0;
        }

        let mut t: u32 = self.cycles as u32 + cycles as u32;

        while t >= 0x200 {
            self.outgoing = self.outgoing << 1 | ((self.sb & 0x80) >> 7);
            self.sb = (self.sb << 1) | 0x1;
            self.bits += 0x1;
            t -= 0x200;

            if self.bits == 0x8 {
                self.output.push(self.outgoing);
                self.sc &= 0x7F;
                (self.cycles, self.bits, self.outgoing) = (0x0, 0x0, 0x0);
                return 0x08;
            }
        }

        self.cycles = t as u16;

        0x0
    }

    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.output)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bus/serial.rs"]
mod serial;
