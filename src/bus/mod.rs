use crate::{
    bus::{
        apu::AudioProccesingUnit,
        dma::DirectMemoryAccess,
        joy::{Button, Joypad},
        ppu::PixelProcessingUnit,
        serial::Serial,
        timer::Timer,
    },
    cartridge::Cartridge,
};

mod apu;
pub mod dma;
pub mod joy;
mod ppu;
mod serial;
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
    pub iereg: u8,
    pub ifreg: u8,
    pub ppu: PixelProcessingUnit,
    pub timer: Timer,
    pub dma: DirectMemoryAccess,
    joy: Joypad,
    pub serial: Serial,
    pub apu: AudioProccesingUnit,
}

impl Default for Bus {
    fn default() -> Self {
        Bus {
            car: Cartridge::new(),
            wram: [0x0; 8192],
            hram: [0x0; 127],
            iereg: 0x0,
            ifreg: 0x0,
            ppu: PixelProcessingUnit::default(),
            timer: Timer::default(),
            dma: DirectMemoryAccess::default(),
            joy: Joypad::default(),
            serial: Serial::default(),
            apu: AudioProccesingUnit::default(),
        }
    }
}

pub trait PostBootDmgBus {
    fn post(car: Cartridge) -> Bus;
}

pub(super) trait PostBootDmg {
    fn post() -> Self;
}

impl PostBootDmgBus for Bus {
    fn post(mut car: Cartridge) -> Bus {
        car.use_rtc_cycle_clock();

        Bus {
            car,
            wram: [0x0; 8192],
            hram: [0x0; 127],
            iereg: 0x00,
            ifreg: 0x01,
            ppu: PixelProcessingUnit::post(),
            timer: Timer::post(),
            dma: DirectMemoryAccess::default(),
            joy: Joypad::post(),
            serial: Serial::post(),
            apu: AudioProccesingUnit::post(),
        }
    }
}

impl Bus {
    pub fn read_byte(&self, addr: u16) -> Option<u8> {
        match get_region(addr) {
            (0x0000, 0x7FFF) => self.car.read_byte(addr), // C ROM,
            (0x8000, 0x9FFF) => Some(self.ppu.vram[(addr - 0x8000) as usize]), // VRAM,
            (0xA000, 0xBFFF) => self.car.read_byte(addr), // C RAM,
            (0xC000, 0xDFFF) => Some(self.wram[(addr - 0xC000) as usize]), // WRAM
            (0xE000, 0xFDFF) => Some(self.wram[(addr - 0xE000) as usize]), // WRAM ECHO,
            (0xFE00, 0xFE9F) => Some(self.ppu.oam[(addr - 0xFE00) as usize]), // OAM,
            (0xFEA0, 0xFEFF) => Some(0xFF),               // UNUSABLE,
            (0xFF00, 0xFF7F) => match addr {
                0xFF00 => Some(self.joy.read()),
                0xFF01..=0xFF02 => self.serial.read_byte(addr),
                0xFF04 => Some((self.timer.div >> 8) as u8),
                0xFF05 => Some(self.timer.tima.0),
                0xFF06 => Some(self.timer.tma),
                0xFF07 => Some(self.timer.tac | 0xF8),
                0xFF0F => Some(self.ifreg | 0xE0),
                0xFF10..=0xFF3F => self.apu.read_byte(addr),
                0xFF40 => Some(self.ppu.lcdc.0),
                0xFF41 => Some(self.ppu.stat | 0x80),
                0xFF42 => Some(self.ppu.scy),
                0xFF43 => Some(self.ppu.scx),
                0xFF44 => Some(self.ppu.ly),
                0xFF45 => Some(self.ppu.lyc),
                0xFF46 => Some(0x0),
                0xFF47 => Some(self.ppu.bgp),
                0xFF48 => Some(self.ppu.obp0),
                0xFF49 => Some(self.ppu.obp1),
                0xFF4A => Some(self.ppu.wy),
                0xFF4B => Some(self.ppu.wx),
                _ => Some(0xFF),
            }, // IO REG,
            (0xFF80, 0xFFFE) => Some(self.hram[(addr - 0xFF80) as usize]), // HRAM
            (0xFFFF, 0xFFFF) => Some(self.iereg),         // INTERRUPT ENABLE,
            _ => None,
        }
    }

    pub fn write_byte(&mut self, addr: u16, byte: u8) -> Option<()> {
        match get_region(addr) {
            (0x0000, 0x7FFF) => self.car.write_byte(addr, byte), // C ROM,
            (0x8000, 0x9FFF) => Some(self.ppu.vram[(addr - 0x8000) as usize] = byte), // VRAM,
            (0xA000, 0xBFFF) => self.car.write_byte(addr, byte), // C RAM,
            (0xC000, 0xDFFF) => Some(self.wram[(addr - 0xC000) as usize] = byte), // WRAM
            (0xE000, 0xFDFF) => Some(self.wram[(addr - 0xE000) as usize] = byte), // WRAM ECHO,
            (0xFE00, 0xFE9F) => Some(self.ppu.oam[(addr - 0xFE00) as usize] = byte), // OAM,
            (0xFEA0, 0xFEFF) => Some(()),                        // UNUSABLE,
            (0xFF00, 0xFF7F) => match addr {
                0xFF00 => Some(if self.joy.write(byte) {
                    self.ifreg |= 0x10
                }),
                0xFF01..=0xFF02 => self.serial.write_byte(addr, byte),
                0xFF04 => Some({
                    let old_div = self.timer.div;
                    self.timer.write(addr, byte);
                    self.apu.div_transition(old_div, self.timer.div);
                }),
                0xFF05..=0xFF07 => Some(self.timer.write(addr, byte)),
                0xFF0F => Some(self.ifreg = byte),
                0xFF10..=0xFF3F => self.apu.write_byte(addr, byte),
                0xFF40 => Some(if self.ppu.set_lcdc(byte) {
                    self.ifreg |= 0x02
                }),
                0xFF41 => Some({
                    self.ppu.stat = (self.ppu.stat & 0x07) | (byte & 0x78);
                    if self.ppu.stat_req() {
                        self.ifreg |= 0x02;
                    }
                }),
                0xFF42 => Some(self.ppu.scy = byte),
                0xFF43 => Some(self.ppu.scx = byte),
                0xFF44 => Some(()),
                0xFF45 => Some({
                    self.ppu.set_lyc(byte);
                    if self.ppu.stat_req() {
                        self.ifreg |= 0x02;
                    }
                }),
                0xFF46 => Some(self.dma.start(byte)),
                0xFF47 => Some(self.ppu.bgp = byte),
                0xFF48 => Some(self.ppu.obp0 = byte),
                0xFF49 => Some(self.ppu.obp1 = byte),
                0xFF4A => Some(self.ppu.wy = byte),
                0xFF4B => Some(self.ppu.wx = byte),
                _ => Some(()),
            }, // IO REG,
            (0xFF80, 0xFFFE) => Some(self.hram[(addr - 0xFF80) as usize] = byte), // HRAM
            (0xFFFF, 0xFFFF) => Some(self.iereg = byte),         // INTERRUPT ENABLE,
            _ => None,
        }
    }

    pub(crate) fn tick_rtc(&mut self, cycles: u32) {
        self.car.tick_rtc(cycles);
    }

    pub fn press_button(&mut self, button: Button) {
        if self.joy.press(button) {
            self.ifreg |= 0x10
        }
    }

    pub fn release_button(&mut self, button: Button) {
        self.joy.release(button)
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
#[path = "../../tests/unit/bus/bus.rs"]
mod bus;

mod frontend_access;
