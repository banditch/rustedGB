use std::io::Error;
use ux::{u2, u4, u5, u7, u9};

mod rtc;

use crate::cartridge::rtc::RTCStr;

#[derive(Debug)]
enum Mbc {
    RomOnly,
    Mbc1 {
        ram_enabled: bool,
        rom_bank: u5,
        bank: u2,
        mode: bool,
    },
    Mbc2 {
        ram_enabled: bool,
        rom_bank: u4,
    },
    Mbc3 {
        ram_enabled: bool,
        rom_bank: u7,
        bank: u8,
        rtc: Option<RTCStr>,
    },
    Mbc5 {
        ram_enabled: bool,
        rom_bank: u9,
        bank: u4,
        rumble: bool,
    },
}

#[derive(Debug)]
pub struct Cartridge {
    data: Vec<u8>,
    ram: Vec<u8>,
    title: Option<String>,
    mbc: Mbc,
    ctype: u8,
    rom_size: u8,
    ram_size: u8,
}

fn error() -> Error {
    return std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid rom");
}

impl Cartridge {
    pub fn new() -> Cartridge {
        Cartridge {
            data: vec![0x0; 32768],
            ram: Vec::new(),
            title: None,
            mbc: Mbc::RomOnly,
            ctype: 0x00,    // 0x0147
            rom_size: 0x00, // 0x0148
            ram_size: 0x00, // 0x0149
        }
    }

    pub fn load(path: &str) -> Result<Cartridge, std::io::Error> {
        let rom: Vec<u8> = std::fs::read(path)?;
        let mut car = Cartridge::new();
        if rom.len() < 0x150 {
            return Err(error());
        }

        car.data = rom;
        car.ctype = car.data[0x0147];
        car.rom_size = car.data[0x0148];

        car.ram_size = car.data[0x0149];

        match car.ctype {
            0x0 => {
                if car.rom_size != 0 || car.ram_size != 0 {
                    return Err(error());
                }
            }
            0x1..=0x3 => {
                car.mbc = Mbc::Mbc1 {
                    ram_enabled: false,
                    rom_bank: u5::new(0x1),
                    bank: u2::new(0x0),
                    mode: false,
                };

                match car.ctype {
                    0x1 => {
                        if car.rom_size > 0x06 || car.ram_size != 0 {
                            return Err(error());
                        }
                    }
                    0x2..=0x3 => {
                        if car.rom_size > 0x06 || ![0x0, 0x2, 0x3].contains(&car.ram_size) {
                            return Err(error());
                        }
                    }
                    _ => unreachable!(),
                }
            }
            0x5..=0x6 => {
                car.mbc = Mbc::Mbc2 {
                    ram_enabled: false,
                    rom_bank: u4::new(0x1),
                };

                if car.rom_size > 0x03 || car.ram_size != 0x00 {
                    return Err(error());
                }

                car.ram = vec![0x0; 0x200];
            }
            0xF..=0x13 => {
                car.mbc = Mbc::Mbc3 {
                    ram_enabled: false,
                    rom_bank: u7::new(0x1),
                    bank: 0x0,
                    rtc: if [0xF, 0x10].contains(&car.ctype) {
                        Some(RTCStr::default())
                    } else {
                        None
                    },
                };
                if car.rom_size > 0x06 {
                    return Err(error());
                }

                match car.ctype {
                    0xF | 0x11 => {
                        if car.ram_size != 0x00 {
                            return Err(error());
                        }
                    }
                    0x10..=0x13 => {
                        if !(0x02..=0x03).contains(&car.ram_size) {
                            return Err(error());
                        }
                    }
                    _ => (),
                }
            }
            0x19..=0x1E => {
                car.mbc = Mbc::Mbc5 {
                    ram_enabled: false,
                    rom_bank: u9::new(0x1),
                    bank: u4::new(0x0),
                    rumble: false,
                };

                if car.rom_size > 0x08 {
                    return Err(error());
                }

                match car.ctype {
                    0x19 | 0x1C => {
                        if car.ram_size != 0x00 {
                            return Err(error());
                        }
                    }
                    0x1A..=0x1B => {
                        if !(0x02..=0x05).contains(&car.ram_size) {
                            return Err(error());
                        }
                    }
                    0x1D..=0x1E => {
                        if ![0x02, 0x03, 0x05].contains(&car.ram_size) {
                            return Err(error());
                        }
                    }
                    _ => (),
                }
            }
            _ => return Err(error()),
        }

        let size = 32768usize << car.rom_size;

        if car.data.len() != size {
            return Err(error());
        }

        match car.ram_size {
            0x02 => car.ram = vec![0x0; 0x2000],
            0x03 => car.ram = vec![0x0; 0x8000],
            0x04 => car.ram = vec![0x0; 0x20000],
            0x05 => car.ram = vec![0x0; 0x10000],
            _ => (),
        }

        Ok(car)
    }

    pub fn read_byte(&self, addr: u16) -> Option<u8> {
        match &self.mbc {
            Mbc::RomOnly => {
                if addr < 0x8000 {
                    Some(self.data[addr as usize])
                } else {
                    None
                }
            }
            Mbc::Mbc1 {
                ram_enabled,
                rom_bank,
                bank,
                mode,
            } => match addr {
                0x0000..=0x3FFF => {
                    let sel_bank = if *mode {
                        (u8::from(*bank) as usize) << 5
                    } else {
                        0
                    };

                    let mask = (self.data.len() / 0x4000) - 1;
                    let index = (sel_bank & mask) * 0x4000 + addr as usize;

                    Some(self.data[index])
                }
                0x4000..=0x7FFF => {
                    let sel_bank = ((u8::from(*bank) as usize) << 5) | u8::from(*rom_bank) as usize;

                    let mask = (self.data.len() / 0x4000) - 1;
                    let index = (sel_bank & mask) * 0x4000 + (addr as usize - 0x4000);

                    Some(self.data[index])
                }
                0xA000..=0xBFFF => {
                    if !*ram_enabled || self.ram.is_empty() {
                        return Some(0xFF);
                    }

                    let sel_bank = if *mode { *bank } else { u2::new(0) };

                    let mask = (self.ram.len() / 0x2000) - 1;
                    let index =
                        (u8::from(sel_bank) as usize & mask) * 0x2000 + (addr as usize - 0xA000);

                    Some(self.ram[index])
                }
                _ => None,
            },
            Mbc::Mbc2 {
                ram_enabled,
                rom_bank,
            } => match addr {
                0x0000..=0x3FFF => Some(self.data[addr as usize]),
                0x4000..=0x7FFF => {
                    let mask = (self.data.len() / 0x4000) - 1;
                    let bank = u8::from(*rom_bank) as usize;
                    let index = (bank & mask) * 0x4000 + (addr as usize - 0x4000);
                    Some(self.data[index])
                }
                0xA000..=0xBFFF => {
                    if !*ram_enabled || self.ram.is_empty() {
                        return Some(0xFF);
                    }
                    let index = (addr & 0x01FF) as usize;
                    Some(0xF0 | (self.ram[index] & 0x0F))
                }
                _ => None,
            },
            Mbc::Mbc3 {
                ram_enabled,
                rom_bank,
                bank,
                rtc,
            } => match addr {
                0x0000..=0x3FFF => Some(self.data[addr as usize]),
                0x4000..=0x7FFF => {
                    let mask = (self.data.len() / 0x4000) - 1;
                    let bank = u8::from(*rom_bank) as usize;
                    let index = (bank & mask) * 0x4000 + (addr as usize - 0x4000);
                    Some(self.data[index])
                }
                0xA000..=0xBFFF => {
                    if !*ram_enabled {
                        return Some(0xFF);
                    }

                    if (0x08..=0x0C).contains(bank) {
                        if let Some(clock) = rtc {
                            return Some(clock.read(*bank));
                        }
                        return Some(0xFF);
                    }

                    if self.ram.is_empty() || *bank > 0x03 {
                        return Some(0xFF);
                    }

                    let mask = (self.ram.len() / 0x2000) - 1;
                    let index = (*bank as usize & mask) * 0x2000 + (addr as usize - 0xA000);

                    Some(self.ram[index])
                }
                _ => None,
            },
            Mbc::Mbc5 {
                ram_enabled,
                rom_bank,
                bank,
                ..
            } => match addr {
                0x0000..=0x3FFF => Some(self.data[addr as usize]),
                0x4000..=0x7FFF => {
                    let mask = (self.data.len() / 0x4000) - 1;
                    let bank = u16::from(*rom_bank) as usize;
                    Some(self.data[(bank & mask) * 0x4000 + (addr as usize - 0x4000)])
                }
                0xA000..=0xBFFF => {
                    if !*ram_enabled || self.ram.is_empty() {
                        return Some(0xFF);
                    }
                    let mask = (self.ram.len() / 0x2000) - 1;
                    Some(
                        self.ram
                            [(u8::from(*bank) as usize & mask) * 0x2000 + (addr as usize - 0xA000)],
                    )
                }
                _ => None,
            },
        }
    }

    pub fn write_byte(&mut self, addr: u16, byte: u8) -> Option<()> {
        match &mut self.mbc {
            Mbc::Mbc1 {
                ram_enabled,
                rom_bank,
                bank,
                mode,
            } => match addr {
                0x0000..=0x1FFF => Some(*ram_enabled = byte & 0x0F == 0x0A),
                0x2000..=0x3FFF => Some(
                    *rom_bank = if byte & 0x1F != 0 {
                        u5::new(byte & 0x1F)
                    } else {
                        u5::new(1)
                    },
                ),
                0x4000..=0x5FFF => Some(*bank = u2::new(byte & 0x03)),
                0x6000..=0x7FFF => Some(*mode = byte & 0x01 != 0),
                0xA000..=0xBFFF => {
                    if !*ram_enabled || self.ram.is_empty() {
                        return Some(());
                    }
                    let sel_bank: u2 = if *mode { *bank } else { u2::new(0) };
                    let mask = (self.ram.len() / 0x2000) - 1;
                    let index =
                        (u8::from(sel_bank) as usize & mask) * 0x2000 + (addr as usize - 0xA000);
                    self.ram[index] = byte;
                    Some(())
                }
                _ => None,
            },
            Mbc::Mbc2 {
                ram_enabled,
                rom_bank,
            } => match addr {
                0x0000..=0x3FFF if addr & 0x0100 == 0 => Some(*ram_enabled = byte & 0x0F == 0x0A),
                0x0000..=0x3FFF if addr & 0x0100 != 0 => Some(
                    *rom_bank = if byte & 0x0F != 0 {
                        u4::new(byte & 0x0F)
                    } else {
                        u4::new(1)
                    },
                ),
                0x4000..=0x7FFF => Some(()),
                0xA000..=0xBFFF if *ram_enabled => {
                    Some(self.ram[(addr & 0x01FF) as usize] = byte & 0x0F)
                }
                0xA000..=0xBFFF => Some(()),
                _ => None,
            },
            Mbc::Mbc3 {
                ram_enabled,
                rom_bank,
                bank,
                rtc,
            } => match addr {
                0x0000..=0x1FFF => Some(*ram_enabled = byte & 0x0F == 0x0A),
                0x2000..=0x3FFF => Some(
                    *rom_bank = if byte & 0x7F != 0 {
                        u7::new(byte & 0x7F)
                    } else {
                        u7::new(1)
                    },
                ),
                0x4000..=0x5FFF => Some(*bank = byte),
                0x6000..=0x7FFF => {
                    if let Some(clock) = rtc {
                        clock.latch(byte);
                    }

                    Some(())
                }
                0xA000..=0xBFFF => {
                    if !*ram_enabled {
                        return Some(());
                    }

                    if (0x08..=0x0C).contains(bank) {
                        if let Some(clock) = rtc {
                            clock.write(*bank, byte);
                        }
                        return Some(());
                    }

                    if self.ram.is_empty() || *bank > 0x03 {
                        return Some(());
                    }

                    let mask = (self.ram.len() / 0x2000) - 1;
                    let index = (*bank as usize & mask) * 0x2000 + (addr as usize - 0xA000);

                    self.ram[index] = byte;

                    Some(())
                }
                _ => None,
            },
            Mbc::Mbc5 {
                ram_enabled,
                rom_bank,
                bank,
                rumble,
            } => match addr {
                0x0000..=0x1FFF => Some(*ram_enabled = byte & 0x0F == 0x0A),
                0x2000..=0x2FFF => {
                    Some(*rom_bank = u9::new(u16::from(*rom_bank) & 0x100 | byte as u16))
                }
                0x3000..=0x3FFF => Some(
                    *rom_bank = u9::new(u16::from(*rom_bank) & 0x0FF | ((byte & 0x01) as u16) << 8),
                ),
                0x4000..=0x5FFF => {
                    if (0x1C..=0x1E).contains(&self.ctype) {
                        *bank = u4::new(byte & 0x07);
                        *rumble = byte & 0x08 != 0;
                    } else {
                        *bank = u4::new(byte & 0x0F);
                    }

                    Some(())
                }
                0x6000..=0x7FFF => Some(()),
                0xA000..=0xBFFF => {
                    if !*ram_enabled || self.ram.is_empty() {
                        return Some(());
                    }

                    let mask = (self.ram.len() / 0x2000) - 1;
                    let index =
                        (u8::from(*bank) as usize & mask) * 0x2000 + (addr as usize - 0xA000);

                    self.ram[index] = byte;

                    Some(())
                }
                _ => None,
            },
            Mbc::RomOnly => Some(()),
            _ => None,
        }
    }

    pub fn load_ram(&mut self, path: &str) -> Result<(), Error> {
        let loaded: Vec<u8> = std::fs::read(path)?;

        if loaded.len() != self.ram.len() {
            return Err(error());
        };

        self.ram = loaded;

        Ok(())
    }

    pub fn save_ram(&self, path: &str) -> Result<(), Error> {
        std::fs::write(path, &self.ram)
    }

    pub fn load_rtc(&mut self, path: &str) -> Result<(), Error> {
        if let Mbc::Mbc3 {
            rtc: Some(clock), ..
        } = &mut self.mbc
        {
            return clock.load(path);
        }

        Ok(())
    }

    pub fn save_rtc(&mut self, path: &str) -> Result<(), Error> {
        if let Mbc::Mbc3 {
            rtc: Some(clock), ..
        } = &mut self.mbc
        {
            return clock.save(path);
        }

        Ok(())
    }

    pub(crate) fn use_rtc_cycle_clock(&mut self) {
        if let Mbc::Mbc3 {
            rtc: Some(clock), ..
        } = &mut self.mbc
        {
            clock.use_cycle_clock();
        }
    }

    pub(crate) fn tick_rtc(&mut self, cycles: u32) {
        if let Mbc::Mbc3 {
            rtc: Some(clock), ..
        } = &mut self.mbc
        {
            clock.tick_cycles(u64::from(cycles));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cartridge/cartridge.rs"]
mod cartridge;
