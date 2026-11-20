#[derive(Debug)]
pub struct Cartridge {
    data: [u8; 32768],
    title: Option<String>,
    ctype: u8,
    roms: u8,
    rams: u8,
}

impl Cartridge {
    pub fn new() -> Cartridge {
        Cartridge {
            data: [0x00; 32768],
            title: None,
            ctype: 0x00, // 0x0147
            roms: 0x00,  // 0x0148
            rams: 0x00,  // 0x0149
        }
    }
    pub fn load(path: &str) -> Result<Cartridge, std::io::Error> {
        let rom: Vec<u8> = std::fs::read(path)?;
        let mut car = Cartridge::new();
        if rom.len() != 32768 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "invalid rom",
            ));
        }
        car.data.copy_from_slice(&rom);
        car.ctype = car.data[0x0147];
        car.roms = car.data[0x0148];
        car.rams = car.data[0x0149];

        if car.ctype != 0x00 || car.roms != 0x00 || car.rams != 0x00 {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "rom not suported",
            ));
        }
        Ok(car)
    }

    pub fn read_byte(&self, addr: u16) -> Option<u8> {
        if addr < 0x8000 {
            Some(self.data[addr as usize])
        } else {
            None
        }
    }

    pub fn write_byte(&mut self, addr: u16, byte: u8) -> Option<()> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load_rom(data: &[u8]) -> Result<Cartridge, std::io::Error> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.gb");

        std::fs::write(&path, data).unwrap();

        Cartridge::load(path.to_str().unwrap())
    }

    fn valid_rom() -> Vec<u8> {
        let mut rom = vec![0; 32768];
        rom[0x0147] = 0x00;
        rom[0x0148] = 0x00;
        rom[0x0149] = 0x00;
        rom
    }

    #[test]
    fn test_valid_rom_loading() {
        let rom = valid_rom();
        let car = load_rom(&rom).unwrap();

        assert_eq!(car.data.len(), 32768);
        assert_eq!(car.ctype, 0x00);
        assert_eq!(car.roms, 0x00);
        assert_eq!(car.rams, 0x00);
    }

    #[test]
    fn test_invalid_rom_size() {
        assert!(load_rom(&vec![0; 16384]).is_err());
        assert!(load_rom(&vec![0; 32767]).is_err());
        assert!(load_rom(&vec![0; 32769]).is_err());
        assert!(load_rom(&vec![0; 65536]).is_err());
    }

    #[test]
    fn test_rom_reading() {
        let mut rom = valid_rom();

        rom[0x0000] = 0x11;
        rom[0x3FFF] = 0x22;
        rom[0x4000] = 0x33;
        rom[0x7FFF] = 0x44;

        let car = load_rom(&rom).unwrap();

        assert_eq!(car.read_byte(0x0000), Some(0x11));
        assert_eq!(car.read_byte(0x3FFF), Some(0x22));
        assert_eq!(car.read_byte(0x4000), Some(0x33));
        assert_eq!(car.read_byte(0x7FFF), Some(0x44));
    }

    #[test]
    fn test_read_outside_rom() {
        let car = load_rom(&valid_rom()).unwrap();

        assert_eq!(car.read_byte(0x8000), None);
        assert_eq!(car.read_byte(0xA000), None);
        assert_eq!(car.read_byte(0xFFFF), None);
    }

    #[test]
    fn test_rom_write_protection() {
        let mut rom = valid_rom();
        rom[0x4000] = 0x42;

        let mut car = load_rom(&rom).unwrap();

        assert_eq!(car.write_byte(0x4000, 0xFF), None);
        assert_eq!(car.read_byte(0x4000), Some(0x42));

        assert_eq!(car.write_byte(0x0000, 0xAA), None);
        assert_eq!(car.read_byte(0x0000), Some(0x00));
    }

    #[test]
    fn test_rom_data_independence() {
        let mut rom = valid_rom();

        rom[0x1000] = 0xAA;
        rom[0x1001] = 0xBB;

        let car = load_rom(&rom).unwrap();

        assert_eq!(car.read_byte(0x1000), Some(0xAA));
        assert_eq!(car.read_byte(0x1001), Some(0xBB));
        assert_eq!(car.read_byte(0x1002), Some(0x00));
    }

    #[test]
    fn test_unsupported_cartridge_type() {
        let mut rom = valid_rom();

        rom[0x0147] = 0x01;

        assert!(load_rom(&rom).is_err());
    }

    #[test]
    fn test_unsupported_rom_size_code() {
        let mut rom = valid_rom();

        rom[0x0148] = 0x01;

        assert!(load_rom(&rom).is_err());
    }

    #[test]
    fn test_unsupported_ram_size_code() {
        let mut rom = valid_rom();

        rom[0x0149] = 0x02;

        assert!(load_rom(&rom).is_err());
    }
}
