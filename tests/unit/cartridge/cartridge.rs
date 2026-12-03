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

    assert_eq!(car.write_byte(0x4000, 0xFF), Some(()));
    assert_eq!(car.read_byte(0x4000), Some(0x42));

    assert_eq!(car.write_byte(0x0000, 0xAA), Some(()));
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

mod mbc2_tests {
    use super::*;
    use std::io::ErrorKind;
    use tempfile::tempdir;

    // Helpers

    fn make_rom(ctype: u8, rom_size: u8, ram_size: u8) -> Vec<u8> {
        let banks = 2usize << rom_size;
        let mut rom = vec![0; banks * 0x4000];

        for bank in 0..banks {
            rom[bank * 0x4000..(bank + 1) * 0x4000].fill(bank as u8);
        }

        rom[0x0147] = ctype;
        rom[0x0148] = rom_size;
        rom[0x0149] = ram_size;

        rom
    }

    fn load_rom(rom: &[u8]) -> Result<Cartridge, Error> {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc2.gb");

        std::fs::write(&path, rom).unwrap();

        Cartridge::load(path.to_str().unwrap())
    }

    fn make_cartridge(rom_size: u8) -> Cartridge {
        load_rom(&make_rom(0x05, rom_size, 0x00)).unwrap()
    }

    // Header and initialization

    #[test]
    fn test_supported_cartridge_types() {
        for ctype in [0x05, 0x06] {
            let car = load_rom(&make_rom(ctype, 0x03, 0x00)).unwrap();

            assert_eq!(car.ctype, ctype);
            assert!(matches!(&car.mbc, Mbc::Mbc2 { .. }));
        }
    }

    #[test]
    fn test_initial_registers() {
        let car = make_cartridge(0x03);

        match &car.mbc {
            Mbc::Mbc2 {
                ram_enabled,
                rom_bank,
            } => {
                assert!(!*ram_enabled);
                assert_eq!(u8::from(*rom_bank), 1);
            }
            _ => panic!("Expected MBC2"),
        }
    }

    #[test]
    fn test_internal_ram_allocation() {
        for ctype in [0x05, 0x06] {
            let car = load_rom(&make_rom(ctype, 0x03, 0x00)).unwrap();

            assert_eq!(car.ram_size, 0x00);
            assert_eq!(car.ram.len(), 0x200);
            assert_eq!(car.ram, vec![0; 0x200]);
        }
    }

    #[test]
    fn test_supported_rom_sizes() {
        for rom_size in 0x00..=0x03 {
            let car = make_cartridge(rom_size);

            assert_eq!(car.data.len(), 32768usize << rom_size);
        }
    }

    #[test]
    fn test_reject_unsupported_rom_sizes() {
        for rom_size in [0x04, 0x05, 0x06, 0x07, 0xFF] {
            let mut rom = make_rom(0x05, 0x03, 0x00);
            rom[0x0148] = rom_size;

            assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);
        }
    }

    #[test]
    fn test_reject_external_ram_sizes() {
        for ctype in [0x05, 0x06] {
            for ram_size in 0x01..=0x05 {
                let rom = make_rom(ctype, 0x03, ram_size);

                assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);
            }
        }
    }

    #[test]
    fn test_reject_incorrect_rom_length() {
        let mut rom = make_rom(0x05, 0x03, 0x00);

        rom.pop();

        assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);

        rom.push(0);
        rom.push(0);

        assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);
    }

    // ROM banking

    #[test]
    fn test_initial_rom_mapping() {
        let car = make_cartridge(0x03);

        assert_eq!(car.read_byte(0x0000), Some(0));
        assert_eq!(car.read_byte(0x3FFF), Some(0));
        assert_eq!(car.read_byte(0x4000), Some(1));
        assert_eq!(car.read_byte(0x7FFF), Some(1));
    }

    #[test]
    fn test_fixed_rom_bank() {
        let mut car = make_cartridge(0x03);

        for bank in 1..=15 {
            car.write_byte(0x2100, bank);

            assert_eq!(car.read_byte(0x0000), Some(0));
            assert_eq!(car.read_byte(0x3FFF), Some(0));
        }
    }

    #[test]
    fn test_select_all_rom_banks() {
        let mut car = make_cartridge(0x03);

        for bank in 1..=15 {
            assert_eq!(car.write_byte(0x2100, bank), Some(()));

            assert_eq!(car.read_byte(0x4000), Some(bank));
            assert_eq!(car.read_byte(0x6000), Some(bank));
            assert_eq!(car.read_byte(0x7FFF), Some(bank));
        }
    }

    #[test]
    fn test_rom_bank_zero_remapping() {
        let mut car = make_cartridge(0x03);

        for byte in [
            0x00, 0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80, 0x90, 0xA0, 0xB0, 0xC0, 0xD0,
            0xE0, 0xF0,
        ] {
            car.write_byte(0x2100, byte);

            assert_eq!(
                car.read_byte(0x4000),
                Some(1),
                "Failed for register value {byte:#04X}"
            );
        }
    }

    #[test]
    fn test_rom_bank_register_mask() {
        let mut car = make_cartridge(0x03);

        for byte in 0u8..=255 {
            car.write_byte(0x2100, byte);

            let bank = match byte & 0x0F {
                0 => 1,
                value => value,
            };

            assert_eq!(
                car.read_byte(0x4000),
                Some(bank),
                "Failed for register value {byte:#04X}"
            );
        }
    }

    #[test]
    fn test_rom_capacity_mask() {
        for rom_size in 0x00..=0x03 {
            let mut car = make_cartridge(rom_size);
            let mask = (2u8 << rom_size) - 1;

            for bank in 1u8..=15 {
                car.write_byte(0x2100, bank);

                assert_eq!(car.read_byte(0x4000), Some(bank & mask));
            }
        }
    }

    #[test]
    fn test_rom_bank_offsets() {
        let mut rom = make_rom(0x05, 0x03, 0x00);

        rom[0x0000] = 0xAB;
        rom[0x3FFF] = 0xCD;

        rom[5 * 0x4000] = 0x12;
        rom[5 * 0x4000 + 0x1234] = 0x34;
        rom[6 * 0x4000 - 1] = 0x56;

        let mut car = load_rom(&rom).unwrap();

        car.write_byte(0x2100, 5);

        assert_eq!(car.read_byte(0x0000), Some(0xAB));
        assert_eq!(car.read_byte(0x3FFF), Some(0xCD));

        assert_eq!(car.read_byte(0x4000), Some(0x12));
        assert_eq!(car.read_byte(0x5234), Some(0x34));
        assert_eq!(car.read_byte(0x7FFF), Some(0x56));
    }

    // Register selection

    #[test]
    fn test_a8_rom_bank_selection() {
        let mut car = make_cartridge(0x03);

        for addr in [0x0100, 0x1100, 0x2100, 0x3FFF] {
            car.write_byte(addr, 0x03);

            assert_eq!(car.read_byte(0x4000), Some(3));

            // ROM bank writes must not enable RAM.
            assert_eq!(car.read_byte(0xA000), Some(0xFF));

            car.write_byte(addr, 0x01);
        }
    }

    #[test]
    fn test_a8_ram_enable_selection() {
        let mut car = make_cartridge(0x03);

        car.write_byte(0x2100, 5);

        for addr in [0x0000, 0x00FF, 0x2000, 0x3EFF] {
            car.write_byte(addr, 0x0A);

            assert_eq!(car.read_byte(0xA000), Some(0xF0));

            // RAM enable writes must not change ROM bank.
            assert_eq!(car.read_byte(0x4000), Some(5));

            car.write_byte(addr, 0x00);

            assert_eq!(car.read_byte(0xA000), Some(0xFF));
        }
    }

    #[test]
    fn test_ram_enable_mask() {
        let mut car = make_cartridge(0x03);

        for byte in 0u8..=255 {
            car.write_byte(0x0000, byte);

            let expected = if byte & 0x0F == 0x0A { 0xF0 } else { 0xFF };

            assert_eq!(car.read_byte(0xA000), Some(expected));
        }
    }

    #[test]
    fn test_unused_rom_writes() {
        let mut car = make_cartridge(0x03);

        car.write_byte(0x2100, 5);
        car.write_byte(0x0000, 0x0A);

        for addr in [0x4000, 0x4100, 0x6000, 0x7FFF] {
            assert_eq!(car.write_byte(addr, 0), Some(()));

            assert_eq!(car.read_byte(0x4000), Some(5));
            assert_eq!(car.read_byte(0xA000), Some(0xF0));
        }
    }

    // Internal RAM

    #[test]
    fn test_ram_initially_disabled() {
        let mut car = make_cartridge(0x03);

        for addr in [0xA000, 0xA1FF, 0xA200, 0xBFFF] {
            assert_eq!(car.read_byte(addr), Some(0xFF));
            assert_eq!(car.write_byte(addr, 0xAB), Some(()));
        }

        assert_eq!(car.ram, vec![0; 0x200]);
    }

    #[test]
    fn test_ram_four_bit_storage() {
        let mut car = make_cartridge(0x03);

        car.write_byte(0x0000, 0x0A);

        for byte in 0u8..=255 {
            car.write_byte(0xA000, byte);

            assert_eq!(car.ram[0], byte & 0x0F);
            assert_eq!(car.read_byte(0xA000), Some(0xF0 | (byte & 0x0F)));
        }
    }

    #[test]
    fn test_ram_all_physical_addresses() {
        let mut car = make_cartridge(0x03);

        car.write_byte(0x0000, 0x0A);

        for offset in 0u16..0x200 {
            let value = ((offset ^ (offset >> 4) ^ (offset >> 8)) & 0x0F) as u8;

            car.write_byte(0xA000 + offset, value);
        }

        for offset in 0u16..0x200 {
            let value = ((offset ^ (offset >> 4) ^ (offset >> 8)) & 0x0F) as u8;

            assert_eq!(car.read_byte(0xA000 + offset), Some(0xF0 | value));
        }
    }

    #[test]
    fn test_ram_mirroring_all_regions() {
        let mut car = make_cartridge(0x03);

        car.write_byte(0x0000, 0x0A);

        car.write_byte(0xA000, 0x03);
        car.write_byte(0xA123, 0x07);
        car.write_byte(0xA1FF, 0x09);

        for mirror in 0u16..16 {
            let base = 0xA000 + mirror * 0x200;

            assert_eq!(car.read_byte(base), Some(0xF3));
            assert_eq!(car.read_byte(base + 0x123), Some(0xF7));
            assert_eq!(car.read_byte(base + 0x1FF), Some(0xF9));
        }
    }

    #[test]
    fn test_ram_write_through_mirror() {
        let mut car = make_cartridge(0x03);

        car.write_byte(0x0000, 0x0A);

        car.write_byte(0xBFFF, 0xAB);
        car.write_byte(0xA200, 0xCD);

        assert_eq!(car.read_byte(0xA1FF), Some(0xFB));
        assert_eq!(car.read_byte(0xA000), Some(0xFD));

        assert_eq!(car.ram[0x1FF], 0x0B);
        assert_eq!(car.ram[0], 0x0D);
    }

    #[test]
    fn test_ram_preserved_when_disabled() {
        let mut car = make_cartridge(0x03);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0xA000, 0x07);

        car.write_byte(0x0000, 0x00);

        assert_eq!(car.read_byte(0xA000), Some(0xFF));

        car.write_byte(0xA000, 0x02);

        car.write_byte(0x0000, 0x0A);

        assert_eq!(car.read_byte(0xA000), Some(0xF7));
    }

    #[test]
    fn test_ram_independent_of_rom_bank() {
        let mut car = make_cartridge(0x03);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0xA000, 0x05);
        car.write_byte(0xA1FF, 0x09);

        for bank in 1..=15 {
            car.write_byte(0x2100, bank);

            assert_eq!(car.read_byte(0xA000), Some(0xF5));
            assert_eq!(car.read_byte(0xA1FF), Some(0xF9));
        }
    }

    // Address boundaries and ROM protection

    #[test]
    fn test_unmapped_addresses() {
        let mut car = make_cartridge(0x03);

        for addr in [0x8000, 0x9FFF, 0xC000, 0xDFFF, 0xFE00, 0xFF00, 0xFFFF] {
            assert_eq!(car.read_byte(addr), None);
            assert_eq!(car.write_byte(addr, 0xFF), None);
        }
    }

    #[test]
    fn test_rom_immutability() {
        let mut car = make_cartridge(0x03);
        let original = car.data.clone();

        for addr in 0u16..=0x7FFF {
            car.write_byte(addr, 0xFF);
        }

        assert_eq!(car.data, original);
    }

    // RAM persistence

    #[test]
    fn test_ram_persistence_roundtrip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc2.sav");

        let rom = make_rom(0x06, 0x03, 0x00);
        let mut original = load_rom(&rom).unwrap();

        original.write_byte(0x0000, 0x0A);

        for offset in 0u16..0x200 {
            original.write_byte(0xA000 + offset, offset as u8);
        }

        original.save_ram(path.to_str().unwrap()).unwrap();

        let saved = std::fs::read(&path).unwrap();

        assert_eq!(saved.len(), 0x200);
        assert!(saved.iter().all(|&byte| byte <= 0x0F));

        let mut restored = load_rom(&rom).unwrap();

        restored.load_ram(path.to_str().unwrap()).unwrap();

        // Loading RAM must not enable it.
        assert_eq!(restored.read_byte(0xA000), Some(0xFF));

        restored.write_byte(0x0000, 0x0A);

        for addr in 0xA000..=0xBFFF {
            assert_eq!(restored.read_byte(addr), original.read_byte(addr));
        }

        assert_eq!(original.ram, restored.ram);
    }

    #[test]
    fn test_ram_loaded_upper_nibble_ignored() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc2.sav");

        std::fs::write(&path, vec![0xA5; 0x200]).unwrap();

        let mut car = make_cartridge(0x03);

        car.load_ram(path.to_str().unwrap()).unwrap();
        car.write_byte(0x0000, 0x0A);

        assert_eq!(car.read_byte(0xA000), Some(0xF5));
        assert_eq!(car.read_byte(0xBFFF), Some(0xF5));
    }

    #[test]
    fn test_ram_reject_incorrect_save_size() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc2.sav");

        let mut car = make_cartridge(0x03);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0xA000, 0x07);

        for size in [0, 0x100, 0x1FF, 0x201, 0x2000] {
            std::fs::write(&path, vec![0; size]).unwrap();

            assert_eq!(
                car.load_ram(path.to_str().unwrap()).unwrap_err().kind(),
                ErrorKind::InvalidData
            );

            assert_eq!(car.read_byte(0xA000), Some(0xF7));
            assert_eq!(car.ram.len(), 0x200);
        }
    }
}

mod mbc2_integration_tests {
    use super::*;
    use crate::{bus::Bus, cpu::Cpu};
    use tempfile::tempdir;

    fn make_cartridge(program: &[u8]) -> Cartridge {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc2.gb");

        let mut rom = vec![0; 0x40000];

        for bank in 0..16 {
            rom[bank * 0x4000..(bank + 1) * 0x4000].fill(bank as u8);
        }

        rom[0x0147] = 0x06;
        rom[0x0148] = 0x03;
        rom[0x0149] = 0x00;

        rom[0x0100..0x0100 + program.len()].copy_from_slice(program);

        std::fs::write(&path, rom).unwrap();

        Cartridge::load(path.to_str().unwrap()).unwrap()
    }

    fn make_bus() -> Bus {
        let mut bus = Bus::default();

        bus.install_cartridge(make_cartridge(&[]));

        bus
    }

    fn run_steps(cpu: &mut Cpu, steps: usize) {
        for _ in 0..steps {
            cpu.frontend_step().unwrap();
        }
    }

    // Bus integration

    #[test]
    fn test_bus_rom_bank_switching() {
        let mut bus = make_bus();

        assert_eq!(bus.read_byte(0x0000), Some(0));
        assert_eq!(bus.read_byte(0x4000), Some(1));

        for bank in 1..=15 {
            assert_eq!(bus.write_byte(0x2100, bank), Some(()));

            assert_eq!(bus.read_byte(0x0000), Some(0));
            assert_eq!(bus.read_byte(0x4000), Some(bank));
            assert_eq!(bus.read_byte(0x7FFF), Some(bank));
        }
    }

    #[test]
    fn test_bus_ram_enable_and_disable() {
        let mut bus = make_bus();

        assert_eq!(bus.read_byte(0xA000), Some(0xFF));

        bus.write_byte(0x0000, 0x0A);
        bus.write_byte(0xA000, 0xAB);

        assert_eq!(bus.read_byte(0xA000), Some(0xFB));

        bus.write_byte(0x0000, 0x00);

        assert_eq!(bus.read_byte(0xA000), Some(0xFF));

        bus.write_byte(0xA000, 0x03);
        bus.write_byte(0x0000, 0x0A);

        assert_eq!(bus.read_byte(0xA000), Some(0xFB));
    }

    #[test]
    fn test_bus_ram_mirroring() {
        let mut bus = make_bus();

        bus.write_byte(0x0000, 0x0A);
        bus.write_byte(0xBFFF, 0xA7);

        for mirror in 0u16..16 {
            assert_eq!(bus.read_byte(0xA1FF + mirror * 0x200), Some(0xF7));
        }

        bus.write_byte(0xA200, 0xBC);

        assert_eq!(bus.read_byte(0xA000), Some(0xFC));
    }

    #[test]
    fn test_bus_cartridge_ram_isolation() {
        let mut bus = make_bus();

        bus.write_byte(0x0000, 0x0A);

        bus.write_byte(0xA000, 0xAB);
        bus.write_byte(0xC000, 0x42);
        bus.write_byte(0xFF80, 0x56);

        assert_eq!(bus.read_byte(0xA000), Some(0xFB));
        assert_eq!(bus.read_byte(0xC000), Some(0x42));
        assert_eq!(bus.read_byte(0xFF80), Some(0x56));

        bus.write_byte(0x2100, 0x0F);

        assert_eq!(bus.read_byte(0xA000), Some(0xFB));
        assert_eq!(bus.read_byte(0xC000), Some(0x42));
        assert_eq!(bus.read_byte(0xFF80), Some(0x56));
    }

    // CPU integration

    #[test]
    fn test_cpu_rom_bank_switching() {
        let program = [
            0x3E, 0x05, // LD A, $05
            0xEA, 0x00, 0x21, // LD ($2100), A
            0xFA, 0x00, 0x40, // LD A, ($4000)
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x05);

        assert_eq!(cpu.frontend_bus().read_byte(0x4000), Some(0x05));

        assert_eq!(cpu.frontend_pc(), 0x0108);
    }

    #[test]
    fn test_cpu_rom_bank_zero_remapping() {
        let program = [
            0x3E, 0x10, // LD A, $10
            0xEA, 0x00, 0x21, // LD ($2100), A
            0xFA, 0x00, 0x40, // LD A, ($4000)
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x01);
    }

    #[test]
    fn test_cpu_ram_write_and_mirrored_read() {
        let program = [
            0x3E, 0x0A, // LD A, $0A
            0xEA, 0x00, 0x00, // LD ($0000), A
            0x3E, 0xAB, // LD A, $AB
            0xEA, 0x00, 0xA0, // LD ($A000), A
            0xFA, 0x00, 0xA2, // LD A, ($A200)
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 5);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0xFB);

        assert_eq!(cpu.frontend_bus().read_byte(0xA000), Some(0xFB));

        assert_eq!(cpu.frontend_bus().read_byte(0xBE00), Some(0xFB));
    }

    #[test]
    fn test_cpu_ram_disable_preserves_data() {
        let program = [
            0x3E, 0x0A, // LD A, $0A
            0xEA, 0x00, 0x00, // Enable RAM
            0x3E, 0x07, // LD A, $07
            0xEA, 0x00, 0xA0, // Write RAM
            0x3E, 0x00, // LD A, $00
            0xEA, 0x00, 0x00, // Disable RAM
            0x3E, 0x02, // LD A, $02
            0xEA, 0x00, 0xA0, // Ignored RAM write
            0xFA, 0x00, 0xA0, // Read disabled RAM
            0x3E, 0x0A, // LD A, $0A
            0xEA, 0x00, 0x00, // Enable RAM
            0xFA, 0x00, 0xA0, // Read preserved data
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 9);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0xFF);

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0xF7);

        assert_eq!(cpu.frontend_bus().read_byte(0xA000), Some(0xF7));
    }
}

mod mbc3_tests {
    use super::*;
    use std::io::ErrorKind;
    use tempfile::tempdir;

    // Helpers

    fn make_rom(ctype: u8, rom_size: u8, ram_size: u8) -> Vec<u8> {
        let banks = 2usize << rom_size;
        let mut rom = vec![0; banks * 0x4000];

        for bank in 0..banks {
            rom[bank * 0x4000..(bank + 1) * 0x4000].fill(bank as u8);
        }

        rom[0x0147] = ctype;
        rom[0x0148] = rom_size;
        rom[0x0149] = ram_size;

        rom
    }

    fn load_rom(rom: &[u8]) -> Result<Cartridge, Error> {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc3.gb");

        std::fs::write(&path, rom).unwrap();

        Cartridge::load(path.to_str().unwrap())
    }

    fn make_cartridge(rom_size: u8, ram_size: u8) -> Cartridge {
        load_rom(&make_rom(0x13, rom_size, ram_size)).unwrap()
    }

    // Header and initialization

    #[test]
    fn test_supported_cartridge_types() {
        for (ctype, ram_size) in [
            (0x0F, 0x00),
            (0x10, 0x03),
            (0x11, 0x00),
            (0x12, 0x03),
            (0x13, 0x03),
        ] {
            let car = load_rom(&make_rom(ctype, 0x06, ram_size)).unwrap();

            assert_eq!(car.ctype, ctype);
            assert!(matches!(&car.mbc, Mbc::Mbc3 { .. }));
        }
    }

    #[test]
    fn test_initial_registers() {
        let car = make_cartridge(0x06, 0x03);

        match &car.mbc {
            Mbc::Mbc3 {
                ram_enabled,
                rom_bank,
                bank,
                ..
            } => {
                assert!(!*ram_enabled);
                assert_eq!(u8::from(*rom_bank), 1);
                assert_eq!(*bank, 0);
            }
            _ => panic!("Expected MBC3"),
        }
    }

    #[test]
    fn test_supported_rom_sizes() {
        for rom_size in 0x00..=0x06 {
            let car = make_cartridge(rom_size, 0x03);

            assert_eq!(car.data.len(), 32768usize << rom_size);
        }
    }

    #[test]
    fn test_reject_unsupported_rom_sizes() {
        for rom_size in [0x07, 0x08, 0x52, 0x53, 0x54, 0xFF] {
            let mut rom = make_rom(0x13, 0x00, 0x03);

            rom[0x0148] = rom_size;

            assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);
        }
    }

    #[test]
    fn test_ram_size_validation() {
        for ctype in 0x0F..=0x13 {
            for ram_size in [0, 1, 2, 3, 4, 5, 0xFF] {
                let valid = match ctype {
                    0x0F | 0x11 => ram_size == 0,
                    _ => (0x02..=0x03).contains(&ram_size),
                };

                let result = load_rom(&make_rom(ctype, 0x00, ram_size));

                if valid {
                    assert!(result.is_ok());
                } else {
                    assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidData);
                }
            }
        }
    }

    #[test]
    fn test_reject_incorrect_rom_length() {
        let mut rom = make_rom(0x13, 0x03, 0x03);

        rom.pop();

        assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);

        rom.push(0);
        rom.push(0);

        assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);
    }

    #[test]
    fn test_ram_allocation() {
        for ctype in [0x0F, 0x11] {
            let car = load_rom(&make_rom(ctype, 0x00, 0x00)).unwrap();

            assert!(car.ram.is_empty());
        }

        for ctype in [0x10, 0x12, 0x13] {
            for (ram_size, expected) in [(0x02, 0x2000), (0x03, 0x8000)] {
                let car = load_rom(&make_rom(ctype, 0x00, ram_size)).unwrap();

                assert_eq!(car.ram.len(), expected);
                assert_eq!(car.ram, vec![0; expected]);
            }
        }
    }

    // ROM banking

    #[test]
    fn test_initial_rom_mapping() {
        let car = make_cartridge(0x06, 0x03);

        assert_eq!(car.read_byte(0x0000), Some(0));
        assert_eq!(car.read_byte(0x3FFF), Some(0));
        assert_eq!(car.read_byte(0x4000), Some(1));
        assert_eq!(car.read_byte(0x7FFF), Some(1));
    }

    #[test]
    fn test_fixed_rom_bank() {
        let mut car = make_cartridge(0x06, 0x03);

        for bank in 1u8..=127 {
            car.write_byte(0x2000, bank);

            assert_eq!(car.read_byte(0x0000), Some(0));
            assert_eq!(car.read_byte(0x3FFF), Some(0));
        }
    }

    #[test]
    fn test_select_all_rom_banks() {
        let mut car = make_cartridge(0x06, 0x03);

        for bank in 1u8..=127 {
            assert_eq!(car.write_byte(0x2000, bank), Some(()));

            assert_eq!(car.read_byte(0x4000), Some(bank));
            assert_eq!(car.read_byte(0x6000), Some(bank));
            assert_eq!(car.read_byte(0x7FFF), Some(bank));
        }
    }

    #[test]
    fn test_rom_bank_register_mask_and_zero_remapping() {
        let mut car = make_cartridge(0x06, 0x03);

        for byte in 0u8..=255 {
            car.write_byte(0x2000, byte);

            let expected = match byte & 0x7F {
                0 => 1,
                value => value,
            };

            assert_eq!(
                car.read_byte(0x4000),
                Some(expected),
                "Failed for register value {byte:#04X}"
            );
        }
    }

    #[test]
    fn test_rom_capacity_mask() {
        for rom_size in 0x00..=0x06 {
            let mut car = make_cartridge(rom_size, 0x03);

            let mask = ((2usize << rom_size) - 1) as u8;

            for bank in 1u8..=127 {
                car.write_byte(0x2000, bank);

                assert_eq!(car.read_byte(0x4000), Some(bank & mask));
            }
        }
    }

    #[test]
    fn test_rom_bank_offsets() {
        let mut rom = make_rom(0x13, 0x06, 0x03);

        rom[0x0000] = 0xAB;
        rom[0x3FFF] = 0xCD;

        rom[127 * 0x4000] = 0x12;
        rom[127 * 0x4000 + 0x1234] = 0x34;
        rom[128 * 0x4000 - 1] = 0x56;

        let mut car = load_rom(&rom).unwrap();

        car.write_byte(0x2000, 127);

        assert_eq!(car.read_byte(0x0000), Some(0xAB));
        assert_eq!(car.read_byte(0x3FFF), Some(0xCD));

        assert_eq!(car.read_byte(0x4000), Some(0x12));
        assert_eq!(car.read_byte(0x5234), Some(0x34));
        assert_eq!(car.read_byte(0x7FFF), Some(0x56));
    }

    // Registers

    #[test]
    fn test_ram_enable_mask() {
        let mut car = make_cartridge(0x00, 0x03);

        for byte in 0u8..=255 {
            car.write_byte(0x0000, byte);

            let expected = if byte & 0x0F == 0x0A { 0x00 } else { 0xFF };

            assert_eq!(car.read_byte(0xA000), Some(expected));
        }
    }

    #[test]
    fn test_bank_selector_preserves_full_byte() {
        let mut car = make_cartridge(0x00, 0x03);

        for value in 0u8..=255 {
            car.write_byte(0x4000, value);

            match &car.mbc {
                Mbc::Mbc3 { bank, .. } => {
                    assert_eq!(*bank, value);
                }
                _ => panic!("Expected MBC3"),
            }
        }
    }

    // RAM banking

    #[test]
    fn test_ram_initially_disabled() {
        let mut car = make_cartridge(0x00, 0x03);

        for bank in 0..=3 {
            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0xFF));
            assert_eq!(car.write_byte(0xA000, 0x42), Some(()));
        }

        assert_eq!(car.ram, vec![0; 0x8000]);
    }

    #[test]
    fn test_ram_full_byte_storage() {
        let mut car = make_cartridge(0x00, 0x03);

        car.write_byte(0x0000, 0x0A);

        for byte in 0u8..=255 {
            car.write_byte(0xA000, byte);

            assert_eq!(car.read_byte(0xA000), Some(byte));
            assert_eq!(car.ram[0], byte);
        }
    }

    #[test]
    fn test_all_ram_banks() {
        let mut car = make_cartridge(0x00, 0x03);

        car.write_byte(0x0000, 0x0A);

        for bank in 0u8..=3 {
            car.write_byte(0x4000, bank);
            car.write_byte(0xA000, 0x10 + bank);
        }

        for bank in 0u8..=3 {
            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0x10 + bank));
        }
    }

    #[test]
    fn test_ram_bank_boundaries() {
        let mut car = make_cartridge(0x00, 0x03);

        car.write_byte(0x0000, 0x0A);

        for bank in 0u8..=3 {
            car.write_byte(0x4000, bank);

            car.write_byte(0xA000, 0x10 + bank);
            car.write_byte(0xA123, 0x20 + bank);
            car.write_byte(0xBFFF, 0x30 + bank);
        }

        for bank in 0u8..=3 {
            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0x10 + bank));

            assert_eq!(car.read_byte(0xA123), Some(0x20 + bank));

            assert_eq!(car.read_byte(0xBFFF), Some(0x30 + bank));

            let base = bank as usize * 0x2000;

            assert_eq!(car.ram[base], 0x10 + bank);
            assert_eq!(car.ram[base + 0x123], 0x20 + bank);
            assert_eq!(car.ram[base + 0x1FFF], 0x30 + bank);
        }
    }

    #[test]
    fn test_8kb_ram_mirroring() {
        let mut car = make_cartridge(0x00, 0x02);

        car.write_byte(0x0000, 0x0A);

        car.write_byte(0x4000, 0);
        car.write_byte(0xA000, 0x42);

        for bank in 0u8..=3 {
            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0x42));
        }

        car.write_byte(0x4000, 3);
        car.write_byte(0xBFFF, 0xAB);

        car.write_byte(0x4000, 0);

        assert_eq!(car.read_byte(0xBFFF), Some(0xAB));
    }

    #[test]
    fn test_ram_preserved_when_disabled() {
        let mut car = make_cartridge(0x00, 0x03);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0x4000, 2);
        car.write_byte(0xA000, 0x42);

        car.write_byte(0x0000, 0x00);

        assert_eq!(car.read_byte(0xA000), Some(0xFF));

        car.write_byte(0xA000, 0x99);

        car.write_byte(0x0000, 0x0A);

        assert_eq!(car.read_byte(0xA000), Some(0x42));
    }

    #[test]
    fn test_rom_and_ram_banks_are_independent() {
        let mut car = make_cartridge(0x06, 0x03);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0x4000, 3);
        car.write_byte(0xA000, 0xAB);

        for rom_bank in 1u8..=127 {
            car.write_byte(0x2000, rom_bank);

            assert_eq!(car.read_byte(0x4000), Some(rom_bank));
            assert_eq!(car.read_byte(0xA000), Some(0xAB));
        }

        for ram_bank in 0u8..=3 {
            car.write_byte(0x4000, ram_bank);

            assert_eq!(car.read_byte(0x4000), Some(127));
        }
    }

    #[test]
    fn test_invalid_bank_selectors() {
        let mut car = make_cartridge(0x00, 0x03);

        car.write_byte(0x0000, 0x0A);

        let original = car.ram.clone();

        for bank in 0x04u8..=255 {
            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0xFF));
            assert_eq!(car.write_byte(0xA000, 0x42), Some(()));
        }

        assert_eq!(car.ram, original);
    }

    #[test]
    fn test_cartridges_without_ram() {
        for ctype in [0x0F, 0x11] {
            let mut car = load_rom(&make_rom(ctype, 0x00, 0x00)).unwrap();

            car.write_byte(0x0000, 0x0A);

            for bank in 0u8..=3 {
                car.write_byte(0x4000, bank);

                assert_eq!(car.read_byte(0xA000), Some(0xFF));

                assert_eq!(car.write_byte(0xA000, 0x42), Some(()));
            }

            assert!(car.ram.is_empty());
        }
    }

    #[test]
    fn test_latch_writes_do_not_modify_banking() {
        let mut car = make_cartridge(0x06, 0x03);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0x2000, 0x42);
        car.write_byte(0x4000, 3);
        car.write_byte(0xA000, 0xAB);

        for addr in [0x6000, 0x7FFF] {
            for value in [0x00, 0x01, 0xFF] {
                assert_eq!(car.write_byte(addr, value), Some(()));

                assert_eq!(car.read_byte(0x4000), Some(0x42));
                assert_eq!(car.read_byte(0xA000), Some(0xAB));
            }
        }
    }

    // Address mapping and ROM protection

    #[test]
    fn test_unmapped_addresses() {
        let mut car = make_cartridge(0x00, 0x03);

        for addr in [0x8000, 0x9FFF, 0xC000, 0xDFFF, 0xFE00, 0xFF00, 0xFFFF] {
            assert_eq!(car.read_byte(addr), None);
            assert_eq!(car.write_byte(addr, 0xFF), None);
        }
    }

    #[test]
    fn test_rom_immutability() {
        let mut car = make_cartridge(0x06, 0x03);

        let original = car.data.clone();

        for addr in 0u16..=0x7FFF {
            car.write_byte(addr, 0xFF);
        }

        assert_eq!(car.data, original);
    }

    // RAM persistence

    #[test]
    fn test_ram_persistence_roundtrip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc3.sav");

        let mut original = make_cartridge(0x00, 0x03);

        original.write_byte(0x0000, 0x0A);

        for bank in 0u8..=3 {
            original.write_byte(0x4000, bank);

            for offset in 0u16..0x2000 {
                let value = (offset as u8).wrapping_add(bank * 17);

                original.write_byte(0xA000 + offset, value);
            }
        }

        original.save_ram(path.to_str().unwrap()).unwrap();

        assert_eq!(std::fs::read(&path).unwrap().len(), 0x8000);

        let mut restored = make_cartridge(0x00, 0x03);

        restored.load_ram(path.to_str().unwrap()).unwrap();

        assert_eq!(restored.read_byte(0xA000), Some(0xFF));

        restored.write_byte(0x0000, 0x0A);

        for bank in 0u8..=3 {
            original.write_byte(0x4000, bank);
            restored.write_byte(0x4000, bank);

            for addr in 0xA000..=0xBFFF {
                assert_eq!(original.read_byte(addr), restored.read_byte(addr));
            }
        }

        assert_eq!(original.ram, restored.ram);
    }

    #[test]
    fn test_invalid_save_preserves_ram() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc3.sav");

        let mut car = make_cartridge(0x00, 0x03);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0x4000, 3);
        car.write_byte(0xBFFF, 0xAB);

        for size in [0, 0x200, 0x2000, 0x7FFF, 0x8001] {
            std::fs::write(&path, vec![0; size]).unwrap();

            assert_eq!(
                car.load_ram(path.to_str().unwrap()).unwrap_err().kind(),
                ErrorKind::InvalidData
            );

            assert_eq!(car.ram.len(), 0x8000);
            assert_eq!(car.read_byte(0xBFFF), Some(0xAB));
        }
    }
}

mod mbc3_integration_tests {
    use super::*;
    use crate::{bus::Bus, cpu::Cpu};
    use tempfile::tempdir;

    // Helpers

    fn make_cartridge(program: &[u8]) -> Cartridge {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc3.gb");

        let mut rom = vec![0; 0x200000];

        for bank in 0..128 {
            rom[bank * 0x4000..(bank + 1) * 0x4000].fill(bank as u8);
        }

        rom[0x0147] = 0x13;
        rom[0x0148] = 0x06;
        rom[0x0149] = 0x03;

        rom[0x0100..0x0100 + program.len()].copy_from_slice(program);

        std::fs::write(&path, rom).unwrap();

        Cartridge::load(path.to_str().unwrap()).unwrap()
    }

    fn make_bus() -> Bus {
        let mut bus = Bus::default();

        bus.install_cartridge(make_cartridge(&[]));

        bus
    }

    fn run_steps(cpu: &mut Cpu, steps: usize) {
        for _ in 0..steps {
            cpu.frontend_step().unwrap();
        }
    }

    // Bus integration

    #[test]
    fn test_bus_rom_bank_switching() {
        let mut bus = make_bus();

        assert_eq!(bus.read_byte(0x0000), Some(0));
        assert_eq!(bus.read_byte(0x4000), Some(1));

        for bank in 1u8..=127 {
            assert_eq!(bus.write_byte(0x2000, bank), Some(()));

            assert_eq!(bus.read_byte(0x0000), Some(0));
            assert_eq!(bus.read_byte(0x4000), Some(bank));
            assert_eq!(bus.read_byte(0x7FFF), Some(bank));
        }
    }

    #[test]
    fn test_bus_ram_bank_switching() {
        let mut bus = make_bus();

        bus.write_byte(0x0000, 0x0A);

        for bank in 0u8..=3 {
            bus.write_byte(0x4000, bank);
            bus.write_byte(0xA000, 0x40 + bank);
            bus.write_byte(0xBFFF, 0x80 + bank);
        }

        for bank in 0u8..=3 {
            bus.write_byte(0x4000, bank);

            assert_eq!(bus.read_byte(0xA000), Some(0x40 + bank));

            assert_eq!(bus.read_byte(0xBFFF), Some(0x80 + bank));
        }
    }

    #[test]
    fn test_bus_ram_enable_and_disable() {
        let mut bus = make_bus();

        assert_eq!(bus.read_byte(0xA000), Some(0xFF));

        bus.write_byte(0x0000, 0x0A);
        bus.write_byte(0x4000, 2);
        bus.write_byte(0xA000, 0x42);

        bus.write_byte(0x0000, 0x00);

        assert_eq!(bus.read_byte(0xA000), Some(0xFF));

        bus.write_byte(0xA000, 0x99);

        bus.write_byte(0x0000, 0x0A);

        assert_eq!(bus.read_byte(0xA000), Some(0x42));
    }

    #[test]
    fn test_bus_invalid_selector_preserves_ram() {
        let mut bus = make_bus();

        bus.write_byte(0x0000, 0x0A);

        for bank in 0u8..=3 {
            bus.write_byte(0x4000, bank);
            bus.write_byte(0xA000, 0x10 + bank);
        }

        for bank in [0x04, 0x08, 0x0C, 0x0D, 0xFF] {
            bus.write_byte(0x4000, bank);

            assert_eq!(bus.read_byte(0xA000), Some(0xFF));

            bus.write_byte(0xA000, 0x99);
        }

        for bank in 0u8..=3 {
            bus.write_byte(0x4000, bank);

            assert_eq!(bus.read_byte(0xA000), Some(0x10 + bank));
        }
    }

    // CPU integration

    #[test]
    fn test_cpu_rom_bank_switching() {
        let program = [
            0x3E, 0x7F, // LD A, $7F
            0xEA, 0x00, 0x20, // LD ($2000), A
            0xFA, 0x00, 0x40, // LD A, ($4000)
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x7F);

        assert_eq!(cpu.frontend_bus().read_byte(0x4000), Some(0x7F));

        assert_eq!(cpu.frontend_pc(), 0x0108);
    }

    #[test]
    fn test_cpu_rom_bank_mask_and_zero_remapping() {
        let program = [
            0x3E, 0xFF, // LD A, $FF
            0xEA, 0x00, 0x20, // LD ($2000), A
            0xFA, 0x00, 0x40, // LD A, ($4000)
            0x3E, 0x80, // LD A, $80
            0xEA, 0x00, 0x20, // LD ($2000), A
            0xFA, 0x00, 0x40, // LD A, ($4000)
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x7F);

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x01);
    }

    #[test]
    fn test_cpu_ram_bank_switching() {
        let program = [
            0x3E, 0x0A, // LD A, $0A
            0xEA, 0x00, 0x00, // Enable RAM
            0x3E, 0x00, // LD A, $00
            0xEA, 0x00, 0x40, // Select RAM bank 0
            0x3E, 0x42, // LD A, $42
            0xEA, 0x00, 0xA0, // Write RAM bank 0
            0x3E, 0x03, // LD A, $03
            0xEA, 0x00, 0x40, // Select RAM bank 3
            0x3E, 0xAB, // LD A, $AB
            0xEA, 0x00, 0xA0, // Write RAM bank 3
            0xFA, 0x00, 0xA0, // Read RAM bank 3
            0x3E, 0x00, // LD A, $00
            0xEA, 0x00, 0x40, // Select RAM bank 0
            0xFA, 0x00, 0xA0, // Read RAM bank 0
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 11);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0xAB);

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x42);
    }

    #[test]
    fn test_cpu_invalid_selector_does_not_modify_ram() {
        let program = [
            0x3E, 0x0A, // LD A, $0A
            0xEA, 0x00, 0x00, // Enable RAM
            0x3E, 0x42, // LD A, $42
            0xEA, 0x00, 0xA0, // Write RAM bank 0
            0x3E, 0x08, // LD A, $08
            0xEA, 0x00, 0x40, // Select RTC register
            0x3E, 0xAB, // LD A, $AB
            0xEA, 0x00, 0xA0, // Ignored write
            0xFA, 0x00, 0xA0, // Read unavailable RTC
            0x3E, 0x00, // LD A, $00
            0xEA, 0x00, 0x40, // Select RAM bank 0
            0xFA, 0x00, 0xA0, // Read preserved RAM
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 9);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0xFF);

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x42);

        assert_eq!(cpu.frontend_bus().read_byte(0xA000), Some(0x42));
    }
}

mod rtc_integration_tests {
    use super::*;
    use crate::{bus::Bus, cpu::Cpu};
    use tempfile::tempdir;

    // Helpers

    fn make_cartridge(ctype: u8, program: &[u8]) -> Cartridge {
        let dir = tempdir().unwrap();
        let path = dir.path().join("rtc.gb");

        let mut rom = vec![0; 0x10000];

        for bank in 0..4 {
            rom[bank * 0x4000..(bank + 1) * 0x4000].fill(bank as u8);
        }

        rom[0x0147] = ctype;
        rom[0x0148] = 0x01;

        rom[0x0149] = match ctype {
            0x10 | 0x12 | 0x13 => 0x03,
            _ => 0x00,
        };

        rom[0x0100..0x0100 + program.len()].copy_from_slice(program);

        std::fs::write(&path, rom).unwrap();

        Cartridge::load(path.to_str().unwrap()).unwrap()
    }

    fn enable(car: &mut Cartridge) {
        car.write_byte(0x0000, 0x0A);
    }

    fn latch(car: &mut Cartridge) {
        car.write_byte(0x6000, 0x00);
        car.write_byte(0x6000, 0x01);
    }

    fn write_register(car: &mut Cartridge, reg: u8, byte: u8) {
        car.write_byte(0x4000, reg);
        car.write_byte(0xA000, byte);
    }

    fn read_register(car: &mut Cartridge, reg: u8) -> u8 {
        car.write_byte(0x4000, reg);
        car.read_byte(0xA000).unwrap()
    }

    fn run_steps(cpu: &mut Cpu, steps: usize) {
        for _ in 0..steps {
            cpu.frontend_step().unwrap();
        }
    }

    // Cartridge integration

    #[test]
    fn test_rtc_availability_by_cartridge_type() {
        for ctype in 0x0F..=0x13 {
            let car = make_cartridge(ctype, &[]);

            match &car.mbc {
                Mbc::Mbc3 { rtc, .. } => {
                    assert_eq!(rtc.is_some(), matches!(ctype, 0x0F | 0x10));
                }
                _ => panic!("Expected MBC3"),
            }
        }
    }

    #[test]
    fn test_rtc_without_external_ram() {
        let mut car = make_cartridge(0x0F, &[]);

        assert!(car.ram.is_empty());

        enable(&mut car);

        write_register(&mut car, 0x0C, 0x40);
        write_register(&mut car, 0x08, 42);

        latch(&mut car);

        assert_eq!(read_register(&mut car, 0x08), 42);

        car.write_byte(0x4000, 0x00);

        assert_eq!(car.read_byte(0xA000), Some(0xFF));
    }

    #[test]
    fn test_rtc_disabled_access() {
        let mut car = make_cartridge(0x10, &[]);

        enable(&mut car);

        write_register(&mut car, 0x0C, 0x40);
        write_register(&mut car, 0x08, 42);

        latch(&mut car);

        car.write_byte(0x0000, 0x00);

        assert_eq!(read_register(&mut car, 0x08), 0xFF);

        write_register(&mut car, 0x08, 10);

        enable(&mut car);
        latch(&mut car);

        assert_eq!(read_register(&mut car, 0x08), 42);
    }

    #[test]
    fn test_rtc_address_mirroring() {
        let mut car = make_cartridge(0x10, &[]);

        enable(&mut car);

        write_register(&mut car, 0x0C, 0x40);

        car.write_byte(0x4000, 0x08);
        car.write_byte(0xBFFF, 42);

        latch(&mut car);

        for addr in 0xA000u16..=0xBFFF {
            assert_eq!(car.read_byte(addr), Some(42));
        }

        car.write_byte(0xA123, 35);

        latch(&mut car);

        assert_eq!(car.read_byte(0xBFFF), Some(35));
    }

    #[test]
    fn test_rtc_and_ram_are_independent() {
        let mut car = make_cartridge(0x10, &[]);

        enable(&mut car);

        for bank in 0u8..=3 {
            car.write_byte(0x4000, bank);
            car.write_byte(0xA000, 0x40 + bank);
        }

        let original_ram = car.ram.clone();

        write_register(&mut car, 0x0C, 0x40);
        write_register(&mut car, 0x08, 42);
        write_register(&mut car, 0x09, 35);

        latch(&mut car);

        assert_eq!(car.ram, original_ram);

        for bank in 0u8..=3 {
            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0x40 + bank));
        }

        assert_eq!(read_register(&mut car, 0x08), 42);

        assert_eq!(read_register(&mut car, 0x09), 35);
    }

    #[test]
    fn test_rtc_does_not_affect_rom_banking() {
        let mut car = make_cartridge(0x10, &[]);

        enable(&mut car);

        write_register(&mut car, 0x0C, 0x40);
        write_register(&mut car, 0x08, 42);

        latch(&mut car);

        for bank in 1u8..=3 {
            car.write_byte(0x2000, bank);

            assert_eq!(car.read_byte(0x4000), Some(bank));

            assert_eq!(read_register(&mut car, 0x08), 42);
        }
    }

    #[test]
    fn test_rtc_unavailable_on_non_timer_cartridges() {
        for ctype in [0x11, 0x12, 0x13] {
            let mut car = make_cartridge(ctype, &[]);

            enable(&mut car);

            let original_ram = car.ram.clone();

            for reg in 0x08..=0x0C {
                write_register(&mut car, reg, 42);

                latch(&mut car);

                assert_eq!(read_register(&mut car, reg), 0xFF);
            }

            assert_eq!(car.ram, original_ram);
        }
    }

    #[test]
    fn test_rtc_latching_when_access_disabled() {
        let mut car = make_cartridge(0x10, &[]);

        enable(&mut car);

        write_register(&mut car, 0x0C, 0x40);
        write_register(&mut car, 0x08, 42);

        car.write_byte(0x0000, 0x00);

        latch(&mut car);

        enable(&mut car);

        assert_eq!(read_register(&mut car, 0x08), 42);
    }

    #[test]
    fn test_cartridge_rtc_persistence_roundtrip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("game.rtc");

        for ctype in [0x0F, 0x10] {
            let mut original = make_cartridge(ctype, &[]);

            enable(&mut original);

            write_register(&mut original, 0x0C, 0xC1);
            write_register(&mut original, 0x08, 42);
            write_register(&mut original, 0x09, 35);
            write_register(&mut original, 0x0A, 21);
            write_register(&mut original, 0x0B, 0xAB);

            original.save_rtc(path.to_str().unwrap()).unwrap();

            let mut restored = make_cartridge(ctype, &[]);

            restored.load_rtc(path.to_str().unwrap()).unwrap();

            enable(&mut restored);
            latch(&mut restored);

            assert_eq!(read_register(&mut restored, 0x08), 42);

            assert_eq!(read_register(&mut restored, 0x09), 35);

            assert_eq!(read_register(&mut restored, 0x0A), 21);

            assert_eq!(read_register(&mut restored, 0x0B), 0xAB);

            assert_eq!(read_register(&mut restored, 0x0C), 0xC1);
        }
    }

    #[test]
    fn test_rtc_persistence_without_rtc() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("game.rtc");

        for ctype in [0x11, 0x12, 0x13] {
            let mut car = make_cartridge(ctype, &[]);

            assert!(car.load_rtc(path.to_str().unwrap()).is_ok());

            assert!(car.save_rtc(path.to_str().unwrap()).is_ok());

            assert!(!path.exists());
        }
    }

    // Bus integration

    #[test]
    fn test_bus_rtc_register_access() {
        let mut bus = Bus::default();

        bus.install_cartridge(make_cartridge(0x0F, &[]));

        bus.write_byte(0x0000, 0x0A);

        // Halt RTC.
        bus.write_byte(0x4000, 0x0C);
        bus.write_byte(0xA000, 0x40);

        // Write seconds.
        bus.write_byte(0x4000, 0x08);
        bus.write_byte(0xA000, 42);

        // Latch.
        bus.write_byte(0x6000, 0x00);
        bus.write_byte(0x6000, 0x01);

        assert_eq!(bus.read_byte(0xA000), Some(42));

        assert_eq!(bus.read_byte(0xBFFF), Some(42));

        bus.write_byte(0x0000, 0x00);

        assert_eq!(bus.read_byte(0xA000), Some(0xFF));
    }

    #[test]
    fn test_bus_rtc_and_ram_switching() {
        let mut bus = Bus::default();

        bus.install_cartridge(make_cartridge(0x10, &[]));

        bus.write_byte(0x0000, 0x0A);

        // RAM bank 2.
        bus.write_byte(0x4000, 0x02);
        bus.write_byte(0xA000, 0xAB);

        // Halt RTC.
        bus.write_byte(0x4000, 0x0C);
        bus.write_byte(0xA000, 0x40);

        // Write seconds.
        bus.write_byte(0x4000, 0x08);
        bus.write_byte(0xA000, 42);

        bus.write_byte(0x6000, 0x00);
        bus.write_byte(0x6000, 0x01);

        assert_eq!(bus.read_byte(0xA000), Some(42));

        bus.write_byte(0x4000, 0x02);

        assert_eq!(bus.read_byte(0xA000), Some(0xAB));

        bus.write_byte(0x4000, 0x08);

        assert_eq!(bus.read_byte(0xA000), Some(42));
    }

    // CPU integration

    #[test]
    fn test_cpu_rtc_write_latch_and_read() {
        let program = [
            0x3E, 0x0A, 0xEA, 0x00, 0x00, // Enable RTC
            0x3E, 0x0C, 0xEA, 0x00, 0x40, // Select Day High
            0x3E, 0x40, 0xEA, 0x00, 0xA0, // Halt RTC
            0x3E, 0x08, 0xEA, 0x00, 0x40, // Select seconds
            0x3E, 0x2A, 0xEA, 0x00, 0xA0, // Write 42
            0x3E, 0x00, 0xEA, 0x00, 0x60, // Latch preparation
            0x3E, 0x01, 0xEA, 0x00, 0x60, // Latch
            0xFA, 0x00, 0xA0, // Read seconds
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(0x0F, &program));

        run_steps(&mut cpu, 15);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 42);

        assert_eq!(cpu.frontend_bus().read_byte(0xA000), Some(42));
    }

    #[test]
    fn test_cpu_rtc_latched_value_remains_frozen() {
        let program = [
            0x3E, 0x0A, 0xEA, 0x00, 0x00, // Enable RTC
            0x3E, 0x0C, 0xEA, 0x00, 0x40, // Select Day High
            0x3E, 0x40, 0xEA, 0x00, 0xA0, // Halt RTC
            0x3E, 0x08, 0xEA, 0x00, 0x40, // Select seconds
            0x3E, 0x0A, 0xEA, 0x00, 0xA0, // Write 10
            0x3E, 0x00, 0xEA, 0x00, 0x60, 0x3E, 0x01, 0xEA, 0x00, 0x60, // Latch 10
            0x3E, 0x14, 0xEA, 0x00, 0xA0, // Write 20
            0xFA, 0x00, 0xA0, // Read latched 10
            0x3E, 0x00, 0xEA, 0x00, 0x60, 0x3E, 0x01, 0xEA, 0x00, 0x60, // Latch 20
            0xFA, 0x00, 0xA0, // Read latched 20
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(0x10, &program));

        run_steps(&mut cpu, 17);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 10);

        run_steps(&mut cpu, 5);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 20);
    }
}

mod mbc5_tests {
    use super::*;
    use std::io::ErrorKind;
    use tempfile::tempdir;

    // Helpers

    fn make_rom(ctype: u8, rom_size: u8, ram_size: u8) -> Vec<u8> {
        let banks = 2usize << rom_size;
        let mut rom = vec![0; banks * 0x4000];

        for bank in 0..banks {
            let base = bank * 0x4000;

            rom[base..base + 0x4000].fill(bank as u8);

            // Store the ninth bank bit separately.
            rom[base + 1] = (bank >> 8) as u8;
        }

        rom[0x0147] = ctype;
        rom[0x0148] = rom_size;
        rom[0x0149] = ram_size;

        rom
    }

    fn load_rom(rom: &[u8]) -> Result<Cartridge, Error> {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc5.gb");

        std::fs::write(&path, rom).unwrap();

        Cartridge::load(path.to_str().unwrap())
    }

    fn make_cartridge(rom_size: u8, ram_size: u8) -> Cartridge {
        load_rom(&make_rom(0x1B, rom_size, ram_size)).unwrap()
    }

    fn select_rom_bank(car: &mut Cartridge, bank: u16) {
        car.write_byte(0x2000, bank as u8);
        car.write_byte(0x3000, (bank >> 8) as u8);
    }

    fn read_rom_bank(car: &Cartridge) -> u16 {
        let low = car.read_byte(0x4000).unwrap() as u16;
        let high = car.read_byte(0x4001).unwrap() as u16;

        low | (high << 8)
    }

    // Header and initialization

    #[test]
    fn test_supported_cartridge_types() {
        for (ctype, ram_size) in [
            (0x19, 0x00),
            (0x1A, 0x04),
            (0x1B, 0x04),
            (0x1C, 0x00),
            (0x1D, 0x05),
            (0x1E, 0x05),
        ] {
            let car = load_rom(&make_rom(ctype, 0x00, ram_size)).unwrap();

            assert_eq!(car.ctype, ctype);
            assert!(matches!(&car.mbc, Mbc::Mbc5 { .. }));
        }
    }

    #[test]
    fn test_initial_registers() {
        let car = make_cartridge(0x00, 0x04);

        match &car.mbc {
            Mbc::Mbc5 {
                ram_enabled,
                rom_bank,
                bank,
                rumble,
            } => {
                assert!(!*ram_enabled);
                assert_eq!(u16::from(*rom_bank), 1);
                assert_eq!(u8::from(*bank), 0);
                assert!(!*rumble);
            }
            _ => panic!("Expected MBC5"),
        }
    }

    #[test]
    fn test_supported_rom_sizes() {
        for rom_size in 0x00..=0x08 {
            let car = make_cartridge(rom_size, 0x02);

            assert_eq!(car.data.len(), 32768usize << rom_size);
        }
    }

    #[test]
    fn test_reject_unsupported_rom_sizes() {
        for rom_size in [0x09, 0x52, 0x53, 0x54, 0xFF] {
            let mut rom = make_rom(0x1B, 0x00, 0x02);
            rom[0x0148] = rom_size;

            assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);
        }
    }

    #[test]
    fn test_ram_size_validation() {
        for ctype in 0x19..=0x1E {
            for ram_size in [0, 1, 2, 3, 4, 5, 6, 0xFF] {
                let valid = match ctype {
                    0x19 | 0x1C => ram_size == 0,
                    0x1A | 0x1B => (2..=5).contains(&ram_size),
                    0x1D | 0x1E => [2, 3, 5].contains(&ram_size),
                    _ => unreachable!(),
                };

                let result = load_rom(&make_rom(ctype, 0x00, ram_size));

                assert_eq!(
                    result.is_ok(),
                    valid,
                    "Type {ctype:#04X}, RAM size {ram_size:#04X}"
                );

                if !valid {
                    assert_eq!(result.unwrap_err().kind(), ErrorKind::InvalidData);
                }
            }
        }
    }

    #[test]
    fn test_ram_allocation() {
        for (ram_size, expected) in [
            (0x02, 0x2000),
            (0x03, 0x8000),
            (0x04, 0x20000),
            (0x05, 0x10000),
        ] {
            let car = make_cartridge(0x00, ram_size);

            assert_eq!(car.ram.len(), expected);
            assert_eq!(car.ram, vec![0; expected]);
        }
    }

    #[test]
    fn test_reject_incorrect_rom_length() {
        let mut rom = make_rom(0x1B, 0x00, 0x02);

        rom.pop();

        assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);

        rom.push(0);
        rom.push(0);

        assert_eq!(load_rom(&rom).unwrap_err().kind(), ErrorKind::InvalidData);
    }

    // ROM banking

    #[test]
    fn test_initial_rom_mapping() {
        let car = make_cartridge(0x08, 0x02);

        assert_eq!(car.read_byte(0x0000), Some(0));
        assert_eq!(car.read_byte(0x3FFF), Some(0));
        assert_eq!(read_rom_bank(&car), 1);
        assert_eq!(car.read_byte(0x7FFF), Some(1));
    }

    #[test]
    fn test_fixed_rom_bank() {
        let mut car = make_cartridge(0x08, 0x02);

        for bank in 0u16..=511 {
            select_rom_bank(&mut car, bank);

            assert_eq!(car.read_byte(0x0000), Some(0));
            assert_eq!(car.read_byte(0x0001), Some(0));
            assert_eq!(car.read_byte(0x3FFF), Some(0));
        }
    }

    #[test]
    fn test_select_all_512_rom_banks() {
        let mut car = make_cartridge(0x08, 0x02);

        for bank in 0u16..=511 {
            select_rom_bank(&mut car, bank);

            assert_eq!(read_rom_bank(&car), bank, "Failed for ROM bank {bank}");

            assert_eq!(car.read_byte(0x7FFF), Some(bank as u8));
        }
    }

    #[test]
    fn test_rom_bank_zero_is_selectable() {
        let mut car = make_cartridge(0x08, 0x02);

        select_rom_bank(&mut car, 511);
        select_rom_bank(&mut car, 0);

        assert_eq!(read_rom_bank(&car), 0);
        assert_eq!(car.read_byte(0x7FFF), Some(0));
    }

    #[test]
    fn test_rom_bank_low_preserves_high_bit() {
        let mut car = make_cartridge(0x08, 0x02);

        for high in [0u16, 0x100] {
            select_rom_bank(&mut car, high | 0xFF);

            for byte in 0u8..=255 {
                car.write_byte(0x2000, byte);

                assert_eq!(read_rom_bank(&car), high | byte as u16);
            }
        }
    }

    #[test]
    fn test_rom_bank_high_preserves_low_byte() {
        let mut car = make_cartridge(0x08, 0x02);

        for low in [0u16, 0x42, 0xFF] {
            select_rom_bank(&mut car, low);

            for byte in 0u8..=255 {
                car.write_byte(0x3000, byte);

                assert_eq!(read_rom_bank(&car), low | (((byte & 0x01) as u16) << 8));
            }
        }
    }

    #[test]
    fn test_rom_capacity_mask() {
        for rom_size in 0x00..=0x08 {
            let mut car = make_cartridge(rom_size, 0x02);
            let mask = ((2usize << rom_size) - 1) as u16;

            for bank in 0u16..=511 {
                select_rom_bank(&mut car, bank);

                assert_eq!(read_rom_bank(&car), bank & mask);
            }
        }
    }

    #[test]
    fn test_rom_bank_offsets() {
        let mut rom = make_rom(0x1B, 0x08, 0x02);

        rom[0x0000] = 0xAB;
        rom[0x3FFF] = 0xCD;

        let base = 511 * 0x4000;

        rom[base] = 0x12;
        rom[base + 0x1234] = 0x34;
        rom[base + 0x3FFF] = 0x56;

        let mut car = load_rom(&rom).unwrap();

        select_rom_bank(&mut car, 511);

        assert_eq!(car.read_byte(0x0000), Some(0xAB));
        assert_eq!(car.read_byte(0x3FFF), Some(0xCD));

        assert_eq!(car.read_byte(0x4000), Some(0x12));
        assert_eq!(car.read_byte(0x5234), Some(0x34));
        assert_eq!(car.read_byte(0x7FFF), Some(0x56));
    }

    // RAM banking

    #[test]
    fn test_ram_enable_mask() {
        let mut car = make_cartridge(0x00, 0x02);

        for byte in 0u8..=255 {
            car.write_byte(0x0000, byte);

            let expected = if byte & 0x0F == 0x0A { 0x00 } else { 0xFF };

            assert_eq!(car.read_byte(0xA000), Some(expected));
        }
    }

    #[test]
    fn test_ram_initially_disabled() {
        let mut car = make_cartridge(0x00, 0x04);

        for bank in 0u8..=15 {
            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0xFF));
            assert_eq!(car.write_byte(0xA000, 0x42), Some(()));
        }

        assert_eq!(car.ram, vec![0; 0x20000]);
    }

    #[test]
    fn test_ram_full_byte_storage() {
        let mut car = make_cartridge(0x00, 0x02);

        car.write_byte(0x0000, 0x0A);

        for byte in 0u8..=255 {
            car.write_byte(0xA000, byte);

            assert_eq!(car.read_byte(0xA000), Some(byte));
            assert_eq!(car.ram[0], byte);
        }
    }

    #[test]
    fn test_all_16_ram_banks() {
        let mut car = make_cartridge(0x00, 0x04);

        car.write_byte(0x0000, 0x0A);

        for bank in 0u8..=15 {
            car.write_byte(0x4000, bank);
            car.write_byte(0xA000, 0x20 + bank);
            car.write_byte(0xBFFF, 0x80 + bank);
        }

        for bank in 0u8..=15 {
            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0x20 + bank));

            assert_eq!(car.read_byte(0xBFFF), Some(0x80 + bank));
        }
    }

    #[test]
    fn test_ram_bank_register_mask() {
        let mut car = make_cartridge(0x00, 0x04);

        for byte in 0u8..=255 {
            car.write_byte(0x4000, byte);

            match &car.mbc {
                Mbc::Mbc5 { bank, rumble, .. } => {
                    assert_eq!(u8::from(*bank), byte & 0x0F);
                    assert!(!*rumble);
                }
                _ => panic!("Expected MBC5"),
            }
        }
    }

    #[test]
    fn test_ram_capacity_mask() {
        for (ram_size, banks) in [(0x02, 1u8), (0x03, 4), (0x04, 16), (0x05, 8)] {
            let mut car = make_cartridge(0x00, ram_size);

            car.write_byte(0x0000, 0x0A);

            for bank in 0..banks {
                car.write_byte(0x4000, bank);
                car.write_byte(0xA000, 0x40 + bank);
            }

            for bank in 0u8..=15 {
                car.write_byte(0x4000, bank);

                assert_eq!(car.read_byte(0xA000), Some(0x40 + (bank & (banks - 1))));
            }
        }
    }

    #[test]
    fn test_ram_preserved_when_disabled() {
        let mut car = make_cartridge(0x00, 0x04);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0x4000, 15);
        car.write_byte(0xA000, 0xAB);

        car.write_byte(0x0000, 0x00);

        assert_eq!(car.read_byte(0xA000), Some(0xFF));

        car.write_byte(0xA000, 0x42);
        car.write_byte(0x0000, 0x0A);

        assert_eq!(car.read_byte(0xA000), Some(0xAB));
    }

    #[test]
    fn test_cartridges_without_ram() {
        for ctype in [0x19, 0x1C] {
            let mut car = load_rom(&make_rom(ctype, 0x00, 0x00)).unwrap();

            car.write_byte(0x0000, 0x0A);

            for bank in 0u8..=15 {
                car.write_byte(0x4000, bank);

                assert_eq!(car.read_byte(0xA000), Some(0xFF));
                assert_eq!(car.write_byte(0xA000, 0x42), Some(()));
            }

            assert!(car.ram.is_empty());
        }
    }

    // Rumble

    #[test]
    fn test_rumble_register_mask() {
        for (ctype, ram_size) in [(0x1C, 0x00), (0x1D, 0x05), (0x1E, 0x05)] {
            let mut car = load_rom(&make_rom(ctype, 0x00, ram_size)).unwrap();

            for byte in 0u8..=255 {
                car.write_byte(0x4000, byte);

                match &car.mbc {
                    Mbc::Mbc5 { bank, rumble, .. } => {
                        assert_eq!(u8::from(*bank), byte & 0x07);

                        assert_eq!(*rumble, byte & 0x08 != 0);
                    }
                    _ => panic!("Expected MBC5"),
                }
            }
        }
    }

    #[test]
    fn test_rumble_does_not_change_ram_bank() {
        let mut car = load_rom(&make_rom(0x1E, 0x00, 0x05)).unwrap();

        car.write_byte(0x0000, 0x0A);

        for bank in 0u8..=7 {
            car.write_byte(0x4000, bank);
            car.write_byte(0xA000, 0x40 + bank);
        }

        for bank in 0u8..=7 {
            car.write_byte(0x4000, bank | 0x08);

            assert_eq!(car.read_byte(0xA000), Some(0x40 + bank));

            car.write_byte(0x4000, bank);

            assert_eq!(car.read_byte(0xA000), Some(0x40 + bank));
        }
    }

    #[test]
    fn test_rumble_independent_of_ram_enable() {
        let mut car = load_rom(&make_rom(0x1C, 0x00, 0x00)).unwrap();

        car.write_byte(0x4000, 0x08);

        assert!(matches!(
            &car.mbc,
            Mbc::Mbc5 {
                ram_enabled: false,
                rumble: true,
                ..
            }
        ));

        car.write_byte(0x4000, 0x00);

        assert!(matches!(&car.mbc, Mbc::Mbc5 { rumble: false, .. }));
    }

    // Address mapping

    #[test]
    fn test_unused_register_writes() {
        let mut car = make_cartridge(0x08, 0x04);

        select_rom_bank(&mut car, 300);

        car.write_byte(0x0000, 0x0A);
        car.write_byte(0x4000, 15);
        car.write_byte(0xA000, 0x42);

        for addr in [0x6000, 0x6FFF, 0x7FFF] {
            for byte in [0x00, 0x01, 0xFF] {
                assert_eq!(car.write_byte(addr, byte), Some(()));

                assert_eq!(read_rom_bank(&car), 300);
                assert_eq!(car.read_byte(0xA000), Some(0x42));
            }
        }
    }

    #[test]
    fn test_unmapped_addresses() {
        let mut car = make_cartridge(0x00, 0x02);

        for addr in [0x8000, 0x9FFF, 0xC000, 0xDFFF, 0xFE00, 0xFF00, 0xFFFF] {
            assert_eq!(car.read_byte(addr), None);
            assert_eq!(car.write_byte(addr, 0xFF), None);
        }
    }

    #[test]
    fn test_rom_immutability() {
        let mut car = make_cartridge(0x01, 0x04);
        let original = car.data.clone();

        for addr in 0u16..=0x7FFF {
            car.write_byte(addr, 0xFF);
        }

        assert_eq!(car.data, original);
    }

    // Persistence

    #[test]
    fn test_ram_persistence_roundtrip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc5.sav");

        for (ctype, ram_size, banks) in [(0x1B, 0x04, 16u8), (0x1E, 0x05, 8u8)] {
            let rom = make_rom(ctype, 0x00, ram_size);
            let mut original = load_rom(&rom).unwrap();

            original.write_byte(0x0000, 0x0A);

            for bank in 0..banks {
                original.write_byte(0x4000, bank);

                for offset in 0u16..0x2000 {
                    let value = (offset as u8).wrapping_add(bank * 13);

                    original.write_byte(0xA000 + offset, value);
                }
            }

            original.save_ram(path.to_str().unwrap()).unwrap();

            assert_eq!(std::fs::read(&path).unwrap().len(), banks as usize * 0x2000);

            let mut restored = load_rom(&rom).unwrap();

            restored.load_ram(path.to_str().unwrap()).unwrap();

            assert_eq!(restored.read_byte(0xA000), Some(0xFF));

            restored.write_byte(0x0000, 0x0A);

            for bank in 0..banks {
                original.write_byte(0x4000, bank);
                restored.write_byte(0x4000, bank);

                for addr in 0xA000..=0xBFFF {
                    assert_eq!(original.read_byte(addr), restored.read_byte(addr));
                }
            }

            assert_eq!(original.ram, restored.ram);
        }
    }
}
mod mbc5_integration_tests {
    use super::*;
    use crate::{bus::Bus, cpu::Cpu};
    use tempfile::tempdir;

    // Helpers

    fn make_cartridge(program: &[u8]) -> Cartridge {
        let dir = tempdir().unwrap();
        let path = dir.path().join("mbc5.gb");

        let mut rom = vec![0; 0x800000];

        for bank in 0..512 {
            let base = bank * 0x4000;

            rom[base..base + 0x4000].fill(bank as u8);
            rom[base + 1] = (bank >> 8) as u8;
        }

        rom[0x0147] = 0x1B;
        rom[0x0148] = 0x08;
        rom[0x0149] = 0x04;

        rom[0x0100..0x0100 + program.len()].copy_from_slice(program);

        std::fs::write(&path, rom).unwrap();

        Cartridge::load(path.to_str().unwrap()).unwrap()
    }

    fn make_bus() -> Bus {
        let mut bus = Bus::default();

        bus.install_cartridge(make_cartridge(&[]));

        bus
    }

    fn run_steps(cpu: &mut Cpu, steps: usize) {
        for _ in 0..steps {
            cpu.frontend_step().unwrap();
        }
    }

    // Bus integration

    #[test]
    fn test_bus_512_rom_banks() {
        let mut bus = make_bus();

        for bank in 0u16..=511 {
            bus.write_byte(0x2000, bank as u8);
            bus.write_byte(0x3000, (bank >> 8) as u8);

            assert_eq!(bus.read_byte(0x4000), Some(bank as u8));

            assert_eq!(bus.read_byte(0x4001), Some((bank >> 8) as u8));

            assert_eq!(bus.read_byte(0x0000), Some(0));
        }
    }

    #[test]
    fn test_bus_16_ram_banks() {
        let mut bus = make_bus();

        bus.write_byte(0x0000, 0x0A);

        for bank in 0u8..=15 {
            bus.write_byte(0x4000, bank);
            bus.write_byte(0xA000, 0x40 + bank);
            bus.write_byte(0xBFFF, 0x80 + bank);
        }

        for bank in 0u8..=15 {
            bus.write_byte(0x4000, bank);

            assert_eq!(bus.read_byte(0xA000), Some(0x40 + bank));

            assert_eq!(bus.read_byte(0xBFFF), Some(0x80 + bank));
        }
    }

    #[test]
    fn test_bus_ram_enable_and_disable() {
        let mut bus = make_bus();

        bus.write_byte(0x0000, 0x0A);
        bus.write_byte(0x4000, 15);
        bus.write_byte(0xA000, 0xAB);

        bus.write_byte(0x0000, 0x00);

        assert_eq!(bus.read_byte(0xA000), Some(0xFF));

        bus.write_byte(0xA000, 0x42);
        bus.write_byte(0x0000, 0x0A);

        assert_eq!(bus.read_byte(0xA000), Some(0xAB));
    }

    #[test]
    fn test_bus_rom_and_ram_banking_independence() {
        let mut bus = make_bus();

        bus.write_byte(0x0000, 0x0A);
        bus.write_byte(0x4000, 15);
        bus.write_byte(0xA000, 0xAB);

        bus.write_byte(0xC000, 0x42);
        bus.write_byte(0xFF80, 0x56);

        for bank in 0u16..=511 {
            bus.write_byte(0x2000, bank as u8);
            bus.write_byte(0x3000, (bank >> 8) as u8);

            assert_eq!(bus.read_byte(0x4000), Some(bank as u8));

            assert_eq!(bus.read_byte(0x4001), Some((bank >> 8) as u8));

            assert_eq!(bus.read_byte(0xA000), Some(0xAB));
            assert_eq!(bus.read_byte(0xC000), Some(0x42));
            assert_eq!(bus.read_byte(0xFF80), Some(0x56));
        }
    }

    // CPU integration

    #[test]
    fn test_cpu_ninth_rom_bank_bit() {
        let program = [
            0x3E, 0x2C, // LD A, $2C
            0xEA, 0x00, 0x20, // ROM bank low
            0x3E, 0x01, // LD A, $01
            0xEA, 0x00, 0x30, // ROM bank high
            0xFA, 0x00, 0x40, // Read low bank marker
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 5);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x2C);

        // Bank $12C = 300.
        assert_eq!(cpu.frontend_bus().read_byte(0x4001), Some(1));
    }

    #[test]
    fn test_cpu_clear_ninth_rom_bank_bit() {
        let program = [
            0x3E, 0x01, 0xEA, 0x00, 0x30, // Set high bit
            0xFA, 0x01, 0x40, // Read high marker
            0x3E, 0x00, 0xEA, 0x00, 0x30, // Clear high bit
            0xFA, 0x01, 0x40, // Read high marker
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 1);

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0);
    }

    #[test]
    fn test_cpu_select_rom_bank_zero() {
        let program = [
            0x3E, 0x00, 0xEA, 0x00, 0x20, // Select bank 0
            0xFA, 0x00, 0x40, // Read ROM bank 0
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0);
    }

    #[test]
    fn test_cpu_ram_bank_15() {
        let program = [
            0x3E, 0x0A, 0xEA, 0x00, 0x00, // Enable RAM
            0x3E, 0x00, 0xEA, 0x00, 0x40, // Select RAM bank 0
            0x3E, 0x42, 0xEA, 0x00, 0xA0, // Write bank 0
            0x3E, 0x0F, 0xEA, 0x00, 0x40, // Select RAM bank 15
            0x3E, 0xAB, 0xEA, 0x00, 0xA0, // Write bank 15
            0xFA, 0x00, 0xA0, // Read bank 15
            0x3E, 0x00, 0xEA, 0x00, 0x40, // Select RAM bank 0
            0xFA, 0x00, 0xA0, // Read bank 0
        ];

        let mut cpu = Cpu::frontend_load(make_cartridge(&program));

        run_steps(&mut cpu, 11);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0xAB);

        run_steps(&mut cpu, 3);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x42);
    }
}
