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
#[path = "../tests/unit/cpu/cartridge.rs"]
mod cartridge;
