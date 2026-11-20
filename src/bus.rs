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

struct Bus {
    wram: [u8; 8192],
    hram: [u8; 127],
}

impl Bus {
    pub fn new() -> Bus {
        Bus {
            wram: [0x0; 8192],
            hram: [0x0; 127],
        }
    }

    fn read_byte(&mut self, addr: u16) -> Option<u8> {
        match get_region(addr) {
            (0x0000, 0x7FFF) => None,                                      // C ROM,
            (0x8000, 0x9FFF) => None,                                      // VRAM,
            (0xA000, 0xBFFF) => None,                                      // C RAM,
            (0xC000, 0xDFFF) => Some(self.wram[(addr - 0xC000) as usize]), // WRAM
            (0xE000, 0xFDFF) => Some(self.wram[(addr - 0xE000) as usize]), // WRAM ECHO,
            (0xFE00, 0xFE9F) => None,                                      // OAM,
            (0xFEA0, 0xFEFF) => None,                                      // UNUSABLE,
            (0xFF00, 0xFF7F) => None,                                      // IO REG,
            (0xFF80, 0xFFFE) => Some(self.hram[(addr - 0xFF80) as usize]), // HRAM
            (0xFFFF, 0xFFFF) => None,                                      // INTERRUPT ENABLE,
            _ => None,
        }
    }

    fn write_byte(&mut self, addr: u16, byte: u8) -> Option<()> {
        match get_region(addr) {
            (0x0000, 0x7FFF) => None, // C ROM,
            (0x8000, 0x9FFF) => None, // VRAM,
            (0xA000, 0xBFFF) => None, // C RAM,
            (0xC000, 0xDFFF) => Some(self.wram[(addr - 0xC000) as usize] = byte), // WRAM
            (0xE000, 0xFDFF) => Some(self.wram[(addr - 0xE000) as usize] = byte), // WRAM ECHO,
            (0xFE00, 0xFE9F) => None, // OAM,
            (0xFEA0, 0xFEFF) => None, // UNUSABLE,
            (0xFF00, 0xFF7F) => None, // IO REG,
            (0xFF80, 0xFFFE) => Some(self.hram[(addr - 0xFF80) as usize] = byte), // HRAM
            (0xFFFF, 0xFFFF) => None, // INTERRUPT ENABLE,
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
        let mut bus = Bus::new();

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
        assert_eq!(bus.write_byte(0xFFFF, 0x42), None);
    }

    #[test]
    fn test_wram_boundaries() {
        let mut bus = Bus::new();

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
        let mut bus = Bus::new();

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
        let mut bus = Bus::new();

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
        let mut bus = Bus::new();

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
        let mut bus = Bus::new();

        for addr in [
            0x0000, 0x7FFF, // Cartridge ROM
            0x8000, 0x9FFF, // VRAM
            0xA000, 0xBFFF, // Cartridge RAM
            0xFE00, 0xFE9F, // OAM
            0xFEA0, 0xFEFF, // Unusable
            0xFF00, 0xFF7F, // I/O
            0xFFFF, // Interrupt enable
        ] {
            assert_eq!(bus.read_byte(addr), None);
            assert_eq!(bus.write_byte(addr, 0x42), None);
        }
    }

    #[test]
    fn test_all_region_boundaries() {
        for (start, end) in REGIONS {
            assert_eq!(get_region(start), (start, end));
            assert_eq!(get_region(end), (start, end));
        }
    }
}
