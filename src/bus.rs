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
mod tests {

    use super::*;

    #[test]
    fn test_get_region() {
        assert_eq!(get_region(0x7FFF), (0x0000, 0x7FFF));
        assert_eq!(get_region(0x8000), (0x8000, 0x9FFF));
        assert_eq!(get_region(0x9FFF), (0x8000, 0x9FFF));
        assert_eq!(get_region(0xA000), (0xA000, 0xBFFF));
        assert_eq!(get_region(0xFFFF), (0xFFFF, 0xFFFF));
    }

    #[test]
    fn test_write_read() {
        let mut bus = Bus::default();

        assert_eq!(bus.write_byte(0xC123, 0x42), Some(()));
        assert_eq!(bus.read_byte(0xC123), Some(0x42));

        assert_eq!(bus.read_byte(0xE123), Some(0x42));

        assert_eq!(bus.write_byte(0xE456, 0xAB), Some(()));
        assert_eq!(bus.read_byte(0xC456), Some(0xAB));

        assert_eq!(bus.write_byte(0xFF80, 0x77), Some(()));
        assert_eq!(bus.read_byte(0xFF80), Some(0x77));

        assert_eq!(bus.write_byte(0xFFFE, 0xFF), Some(()));
        assert_eq!(bus.read_byte(0xFFFE), Some(0xFF));

        assert_eq!(bus.read_byte(0x8000), None);
        assert_eq!(bus.write_byte(0xFFFF, 0x42), Some(()));
    }

    #[test]
    fn test_wram_boundaries() {
        let mut bus = Bus::default();

        for (addr, value) in [
            (0xC000, 0x11),
            (0xCFFF, 0x22),
            (0xD000, 0x33),
            (0xDFFF, 0x44),
        ] {
            assert_eq!(bus.write_byte(addr, value), Some(()));
            assert_eq!(bus.read_byte(addr), Some(value));
        }
    }

    #[test]
    fn test_echo_mirroring() {
        let mut bus = Bus::default();

        for (wram, echo, value) in [
            (0xC000, 0xE000, 0x12),
            (0xCFFF, 0xEFFF, 0x34),
            (0xD000, 0xF000, 0x56),
            (0xDDFF, 0xFDFF, 0x78),
        ] {
            // Write to WRAM, read through Echo.
            assert_eq!(bus.write_byte(wram, value), Some(()));
            assert_eq!(bus.read_byte(echo), Some(value));

            // Write through Echo, read from WRAM.
            let new_value = value ^ 0xFF;
            assert_eq!(bus.write_byte(echo, new_value), Some(()));
            assert_eq!(bus.read_byte(wram), Some(new_value));
        }
    }

    #[test]
    fn test_wram_non_mirrored_region() {
        let mut bus = Bus::default();

        // Echo RAM only mirrors C000-DDFF.
        bus.write_byte(0xC000, 0x11);
        bus.write_byte(0xDDFF, 0x22);
        bus.write_byte(0xDE00, 0x33);
        bus.write_byte(0xDFFF, 0x44);

        assert_eq!(bus.read_byte(0xE000), Some(0x11));
        assert_eq!(bus.read_byte(0xFDFF), Some(0x22));

        // The final 512 bytes of WRAM remain independently usable.
        assert_eq!(bus.read_byte(0xDE00), Some(0x33));
        assert_eq!(bus.read_byte(0xDFFF), Some(0x44));
    }

    #[test]
    fn test_hram_boundaries_and_isolation() {
        let mut bus = Bus::default();

        bus.write_byte(0xFF80, 0xAA);
        bus.write_byte(0xFFFE, 0xBB);
        bus.write_byte(0xC000, 0xCC);

        assert_eq!(bus.read_byte(0xFF80), Some(0xAA));
        assert_eq!(bus.read_byte(0xFFFE), Some(0xBB));
        assert_eq!(bus.read_byte(0xC000), Some(0xCC));
        assert_eq!(bus.read_byte(0xFF81), Some(0x00));
    }

    #[test]
    fn test_unsupported_regions() {
        let mut bus = Bus::default();

        for addr in [0x8000, 0xA000, 0xFE00, 0xFEA0, 0xFF7F] {
            assert_eq!(
                bus.read_byte(addr),
                None,
                "Address {addr:#06X} should be unsupported"
            );

            assert_eq!(
                bus.write_byte(addr, 0x42),
                None,
                "Address {addr:#06X} should reject writes"
            );
        }
    }

    #[test]
    fn test_interrupt_registers_read_write() {
        let mut bus = Bus::default();

        assert_eq!(bus.read_byte(0xFFFF), Some(0));
        assert_eq!(bus.read_byte(0xFF0F), Some(0));

        assert_eq!(bus.write_byte(0xFFFF, 0x1F), Some(()));
        assert_eq!(bus.write_byte(0xFF0F, 0x15), Some(()));

        assert_eq!(bus.read_byte(0xFFFF), Some(0x1F));
        assert_eq!(bus.read_byte(0xFF0F), Some(0x15));

        // The registers must remain independent.
        assert_eq!(bus.write_byte(0xFFFF, 0x03), Some(()));
        assert_eq!(bus.read_byte(0xFF0F), Some(0x15));
    }

    #[test]
    fn test_all_region_boundaries() {
        for (start, end) in REGIONS {
            assert_eq!(get_region(start), (start, end));
            assert_eq!(get_region(end), (start, end));
        }
    }

    // Helper: create a Bus with a synthetic ROM-only cartridge.
    fn bus_with_rom(rom: Vec<u8>) -> Bus {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.gb");

        std::fs::write(&path, rom).unwrap();

        let car = Cartridge::load(path.to_str().unwrap()).unwrap();

        Bus {
            car,
            wram: [0; 8192],
            hram: [0; 127],
            iereg: 0x0,
            ifreg: 0x0,
            timer: TimerData::default(),
        }
    }

    // Helper: create valid 32 KiB ROM data.
    fn valid_rom() -> Vec<u8> {
        let mut rom = vec![0; 32768];

        rom[0x0147] = 0x00; // ROM ONLY
        rom[0x0148] = 0x00; // 32 KiB ROM
        rom[0x0149] = 0x00; // No RAM

        rom
    }

    #[test]
    fn test_bus_cartridge_read() {
        let mut rom = valid_rom();

        rom[0x0000] = 0x11;
        rom[0x3FFF] = 0x22;
        rom[0x4000] = 0x42;
        rom[0x7FFF] = 0x99;

        let mut bus = bus_with_rom(rom);

        assert_eq!(bus.read_byte(0x0000), Some(0x11));
        assert_eq!(bus.read_byte(0x3FFF), Some(0x22));
        assert_eq!(bus.read_byte(0x4000), Some(0x42));
        assert_eq!(bus.read_byte(0x7FFF), Some(0x99));
    }

    #[test]
    fn test_bus_rom_write_protection() {
        let mut rom = valid_rom();
        rom[0x4000] = 0x42;

        let mut bus = bus_with_rom(rom);

        bus.write_byte(0x4000, 0xFF);

        // ROM must remain unchanged.
        assert_eq!(bus.read_byte(0x4000), Some(0x42));
    }

    #[test]
    fn test_bus_cartridge_wram_independence() {
        let mut rom = valid_rom();
        rom[0x4000] = 0x42;

        let mut bus = bus_with_rom(rom);

        bus.write_byte(0xC000, 0xAB);
        bus.write_byte(0xFF80, 0xCD);

        // Cartridge data is unchanged.
        assert_eq!(bus.read_byte(0x4000), Some(0x42));

        // WRAM still works.
        assert_eq!(bus.read_byte(0xC000), Some(0xAB));

        // Echo RAM still mirrors WRAM.
        assert_eq!(bus.read_byte(0xE000), Some(0xAB));

        // HRAM still works.
        assert_eq!(bus.read_byte(0xFF80), Some(0xCD));
    }

    #[test]
    fn test_bus_rom_boundaries() {
        let mut rom = valid_rom();

        rom[0x7FFF] = 0xAA;

        let mut bus = bus_with_rom(rom);

        // Last cartridge ROM address.
        assert_eq!(bus.read_byte(0x7FFF), Some(0xAA));

        // First VRAM address, not cartridge ROM.
        assert_eq!(bus.read_byte(0x8000), None);

        // Cartridge RAM is not implemented yet.
        assert_eq!(bus.read_byte(0xA000), None);
    }
}
