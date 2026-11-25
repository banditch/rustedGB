use crate::{bus::timer::TimerData, cartridge::Cartridge};

mod timer;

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

fn get_region(addr: u16) -> (u16, u16) {
    for reg in REGIONS {
        if (addr >= reg.0) && (addr <= reg.1) {
            return reg;
        }
    }
    unreachable!("every u16 address should belong to a memory region")
}

#[cfg(test)]
#[path = "../../tests/unit/cpu/bus.rs"]
mod bus;
