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
    assert_eq!(car.rom_size, 0x00);
    assert_eq!(car.ram_size, 0x00);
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

    rom[0x0147] = 0x05;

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

mod mbc1_integration_tests {
    use super::*;
    use crate::bus::Bus;
    use crate::cpu::Cpu;

    fn make_cartridge(program: &[u8]) -> Cartridge {
        // 2 MiB ROM, 32 KiB RAM.
        let mut rom = vec![0; 0x200000];

        for bank in 0..128 {
            rom[bank * 0x4000..(bank + 1) * 0x4000].fill(bank as u8);
        }

        rom[0x0147] = 0x03;
        rom[0x0148] = 0x06;
        rom[0x0149] = 0x03;

        rom[0x0100..0x0100 + program.len()].copy_from_slice(program);

        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), &rom).unwrap();

        Cartridge::load(file.path().to_str().unwrap()).unwrap()
    }

    fn make_bus() -> Bus {
        let mut bus = Bus::default();
        bus.install_cartridge(make_cartridge(&[]));
        bus
    }

    // BUS INTEGRATION

    #[test]
    fn test_bus_mbc1_rom_bank_switch() {
        let mut bus = make_bus();

        assert_eq!(bus.read_byte(0x4000), Some(1));

        assert_eq!(bus.write_byte(0x2000, 5), Some(()));

        assert_eq!(bus.read_byte(0x4000), Some(5));
        assert_eq!(bus.read_byte(0x7FFF), Some(5));
        assert_eq!(bus.read_byte(0x0000), Some(0));
    }

    #[test]
    fn test_bus_mbc1_banking_mode() {
        let mut bus = make_bus();

        bus.write_byte(0x4000, 2);

        assert_eq!(bus.read_byte(0x0000), Some(0));
        assert_eq!(bus.read_byte(0x4000), Some(65));

        bus.write_byte(0x6000, 1);

        assert_eq!(bus.read_byte(0x0000), Some(64));
        assert_eq!(bus.read_byte(0x4000), Some(65));
    }

    #[test]
    fn test_bus_mbc1_external_ram() {
        let mut bus = make_bus();

        assert_eq!(bus.read_byte(0xA000), Some(0xFF));

        bus.write_byte(0x0000, 0x0A);

        assert_eq!(bus.write_byte(0xA000, 0x42), Some(()));
        assert_eq!(bus.read_byte(0xA000), Some(0x42));

        bus.write_byte(0x0000, 0);

        assert_eq!(bus.read_byte(0xA000), Some(0xFF));

        bus.write_byte(0x0000, 0x0A);

        assert_eq!(bus.read_byte(0xA000), Some(0x42));
    }

    #[test]
    fn test_bus_mbc1_ram_banking() {
        let mut bus = make_bus();

        bus.write_byte(0x0000, 0x0A);
        bus.write_byte(0x6000, 1);

        for bank in 0..4 {
            bus.write_byte(0x4000, bank);
            bus.write_byte(0xA000, 0x10 + bank);
        }

        for bank in 0..4 {
            bus.write_byte(0x4000, bank);

            assert_eq!(bus.read_byte(0xA000), Some(0x10 + bank));
        }
    }

    // CPU INTEGRATION

    #[test]
    fn test_cpu_mbc1_rom_bank_switch() {
        let program = [
            0x3E, 0x05, // LD A,$05
            0xEA, 0x00, 0x20, // LD ($2000),A
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        cpu.frontend_step().unwrap();
        cpu.frontend_step().unwrap();

        assert_eq!(cpu.frontend_bus().read_byte(0x4000), Some(5));
    }

    #[test]
    fn test_cpu_mbc1_read_selected_rom_bank() {
        let program = [
            0x3E, 0x07, // LD A,$07
            0xEA, 0x00, 0x20, // LD ($2000),A
            0xFA, 0x00, 0x40, // LD A,($4000)
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        for _ in 0..3 {
            cpu.frontend_step().unwrap();
        }

        let af = cpu.frontend_pairs()[0];

        assert_eq!((af >> 8) as u8, 7);
    }

    #[test]
    fn test_cpu_mbc1_external_ram_write_read() {
        let program = [
            0x3E, 0x0A, // LD A,$0A
            0xEA, 0x00, 0x00, // Enable RAM
            0x3E, 0x42, // LD A,$42
            0xEA, 0x00, 0xA0, // LD ($A000),A
            0x3E, 0x00, // LD A,$00
            0xFA, 0x00, 0xA0, // LD A,($A000)
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        for _ in 0..6 {
            cpu.frontend_step().unwrap();
        }

        let af = cpu.frontend_pairs()[0];

        assert_eq!((af >> 8) as u8, 0x42);
    }

    #[test]
    fn test_cpu_mbc1_disabled_ram_read() {
        let program = [
            0xFA, 0x00, 0xA0, // LD A,($A000)
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        cpu.frontend_step().unwrap();

        let af = cpu.frontend_pairs()[0];

        assert_eq!((af >> 8) as u8, 0xFF);
    }
}

mod ram_persistence_tests {
    use super::*;
    use std::io::ErrorKind;
    use tempfile::tempdir;

    fn make_cartridge(ram_size: usize) -> Cartridge {
        let mut car = Cartridge::new();
        car.ram = vec![0; ram_size];
        car
    }

    #[test]
    fn test_save_ram() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("game.sav");

        let mut car = make_cartridge(0x2000);

        car.ram[0] = 0x12;
        car.ram[0x1FFF] = 0x34;

        car.save_ram(path.to_str().unwrap()).unwrap();

        let saved = std::fs::read(&path).unwrap();

        assert_eq!(saved.len(), 0x2000);
        assert_eq!(saved, car.ram);
    }

    #[test]
    fn test_load_ram() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("game.sav");

        let data = vec![0x42; 0x2000];
        std::fs::write(&path, &data).unwrap();

        let mut car = make_cartridge(0x2000);

        car.load_ram(path.to_str().unwrap()).unwrap();

        assert_eq!(car.ram, data);
    }

    #[test]
    fn test_ram_save_load_roundtrip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("game.sav");

        let mut original = make_cartridge(0x8000);

        for (i, byte) in original.ram.iter_mut().enumerate() {
            *byte = ((i / 0x2000) + (i % 251)) as u8;
        }

        original.save_ram(path.to_str().unwrap()).unwrap();

        let mut restored = make_cartridge(0x8000);
        restored.load_ram(path.to_str().unwrap()).unwrap();

        assert_eq!(original.ram, restored.ram);
    }

    #[test]
    fn test_load_ram_invalid_size() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("game.sav");

        let mut car = make_cartridge(0x2000);

        for size in [0, 0x1000, 0x1FFF, 0x2001, 0x8000] {
            std::fs::write(&path, vec![0; size]).unwrap();

            assert_eq!(
                car.load_ram(path.to_str().unwrap()).unwrap_err().kind(),
                ErrorKind::InvalidData
            );
        }
    }

    #[test]
    fn test_invalid_save_preserves_current_ram() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("game.sav");

        let mut car = make_cartridge(0x2000);
        car.ram.fill(0xAB);

        std::fs::write(&path, vec![0; 10]).unwrap();

        assert!(car.load_ram(path.to_str().unwrap()).is_err());
        assert_eq!(car.ram, vec![0xAB; 0x2000]);
    }

    #[test]
    fn test_load_ram_missing_file() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("missing.sav");

        let mut car = make_cartridge(0x2000);

        assert_eq!(
            car.load_ram(path.to_str().unwrap()).unwrap_err().kind(),
            ErrorKind::NotFound
        );
    }

    #[test]
    fn test_save_ram_invalid_path() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("missing").join("game.sav");

        let car = make_cartridge(0x2000);

        assert!(car.save_ram(path.to_str().unwrap()).is_err());
    }

    #[test]
    fn test_save_ram_overwrites_previous_save() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("game.sav");

        std::fs::write(&path, vec![0xFF; 0x8000]).unwrap();

        let mut car = make_cartridge(0x2000);
        car.ram.fill(0x42);

        car.save_ram(path.to_str().unwrap()).unwrap();

        let saved = std::fs::read(&path).unwrap();

        assert_eq!(saved.len(), 0x2000);
        assert_eq!(saved, car.ram);
    }
}
