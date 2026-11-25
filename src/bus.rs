use crate::cartridge::Cartridge;

const REGIONS: [(u16, u16); 10] = [
    (0x0000, 0x7FFF), // C ROM
    (0x8000, 0x9FFF), // VRAM
    (0xA000, 0xBFFF), // C RAM
    (0xC000, 0xDFFF), // WRAM
    (0xE000, 0xFDFF), // WRAM E
    (0xFE00, 0xFE9F), // OAM
    (0xFEA0, 0xFEFF), // UNUSABLE
    (0xFF00, 0xFF7F), // IO REG
    (0xFF80, 0xFFFE), // HRAM
    (0xFFFF, 0xFFFF), // INTERRUPT E
];

#[derive(Debug, Default)]
pub struct TimerData {
    pub div: u16,
    pub tima: (u8, Option<u8>),
    pub tma: u8,
    pub tac: u8,
}

#[derive(Debug)]
pub struct Bus {
    car: Cartridge,
    wram: [u8; 8192],
    hram: [u8; 127],
    iereg: u8,
    ifreg: u8,
    pub timer: TimerData,
}

impl Default for Bus {
    fn default() -> Self {
        Bus {
            car: Cartridge::new(),
            wram: [0x0; 8192],
            hram: [0x0; 127],
            iereg: 0x0,
            ifreg: 0x0,
            timer: TimerData::default(),
        }
    }
}

impl Bus {
    pub fn read_byte(&self, addr: u16) -> Option<u8> {
        match get_region(addr) {
            (0x0000, 0x7FFF) => self.car.read_byte(addr), // C ROM,
            (0x8000, 0x9FFF) => None,                     // VRAM,
            (0xA000, 0xBFFF) => None,                     // C RAM,
            (0xC000, 0xDFFF) => Some(self.wram[(addr - 0xC000) as usize]), // WRAM
            (0xE000, 0xFDFF) => Some(self.wram[(addr - 0xE000) as usize]), // WRAM ECHO,
            (0xFE00, 0xFE9F) => None,                     // OAM,
            (0xFEA0, 0xFEFF) => None,                     // UNUSABLE,
            (0xFF00, 0xFF7F) => match addr {
                0xFF04 => Some((self.timer.div >> 8) as u8),
                0xFF05 => Some(self.timer.tima.0),
                0xFF06 => Some(self.timer.tma),
                0xFF07 => Some(self.timer.tac | 0xF8),
                0xFF0F => Some(self.ifreg),
                _ => None,
            }, // IO REG,
            (0xFF80, 0xFFFE) => Some(self.hram[(addr - 0xFF80) as usize]), // HRAM
            (0xFFFF, 0xFFFF) => Some(self.iereg),         // INTERRUPT ENABLE,
            _ => None,
        }
    }

    pub fn write_byte(&mut self, addr: u16, byte: u8) -> Option<()> {
        match get_region(addr) {
            (0x0000, 0x7FFF) => None, // C ROM,
            (0x8000, 0x9FFF) => None, // VRAM,
            (0xA000, 0xBFFF) => None, // C RAM,
            (0xC000, 0xDFFF) => Some(self.wram[(addr - 0xC000) as usize] = byte), // WRAM
            (0xE000, 0xFDFF) => Some(self.wram[(addr - 0xE000) as usize] = byte), // WRAM ECHO,
            (0xFE00, 0xFE9F) => None, // OAM,
            (0xFEA0, 0xFEFF) => None, // UNUSABLE,
            (0xFF00, 0xFF7F) => match addr {
                0xFF04..=0xFF07 => Some(self.timer.write(addr, byte)),
                0xFF0F => Some(self.ifreg = byte),
                _ => None,
            }, // IO REG,
            (0xFF80, 0xFFFE) => Some(self.hram[(addr - 0xFF80) as usize] = byte), // HRAM
            (0xFFFF, 0xFFFF) => Some(self.iereg = byte), // INTERRUPT ENABLE,
            _ => None,
        }
    }
}

impl TimerData {
    pub fn inc_tima(&mut self) {
        if self.tima.1.is_some() {
            return;
        }
        if self.tima.0 == 0xFF {
            self.tima.1 = Some(0x4);
            self.tima.0 = 0x00;
        } else {
            self.tima.0 += 1
        }
    }

    pub fn signal(&self) -> bool {
        if (self.tac >> 2) & 0x1 == 0 {
            false
        } else {
            let obs = self.tac & 0x3;
            match obs {
                0b00 => (self.div >> 9) & 0x1 != 0,
                0b01 => (self.div >> 3) & 0x1 != 0,
                0b10 => (self.div >> 5) & 0x1 != 0,
                0b11 => (self.div >> 7) & 0x1 != 0,
                _ => unreachable!(),
            }
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        fn div(timer: &mut TimerData) {
            let sig = timer.signal();
            timer.div = 0x0;
            if (sig, timer.signal()) == (true, false) {
                timer.inc_tima();
            }
        }

        fn tac(timer: &mut TimerData, val: u8) {
            let sig = timer.signal();
            timer.tac = val & 0x07;
            if (sig, timer.signal()) == (true, false) {
                timer.inc_tima();
            }
        }

        match addr {
            0xFF04 => div(self),
            0xFF05 => self.tima = (val, None),
            0xFF06 => self.tma = val,
            0xFF07 => tac(self, val),
            _ => unreachable!(),
        }
    }
}

fn get_region(addr: u16) -> (u16, u16) {
    for reg in REGIONS {
        if (addr >= reg.0) && (addr <= reg.1) {
            return reg;
        }
    }
    unreachable!("every u16 address should belong to a memory region")
}

#[cfg(test)]
#[path = "../tests/unit/cpu/bus.rs"]
mod bus;
