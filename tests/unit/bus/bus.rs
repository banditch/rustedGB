use super::*;

#[test]
fn test_get_region() {
    assert_eq!(get_region(0x7FFF), (0x0000, 0x7FFF));
    assert_eq!(get_region(0x8000), (0x8000, 0x9FFF));
    assert_eq!(get_region(0x9FFF), (0x8000, 0x9FFF));
    assert_eq!(get_region(0xA000), (0xA000, 0xBFFF));
    assert_eq!(get_region(0xFE00), (0xFE00, 0xFE9F));
    assert_eq!(get_region(0xFE9F), (0xFE00, 0xFE9F));
    assert_eq!(get_region(0xFEA0), (0xFEA0, 0xFEFF));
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

    // VRAM is now mapped.
    assert_eq!(bus.read_byte(0x8000), Some(0x00));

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
fn test_vram_default_values() {
    let bus = Bus::default();

    assert_eq!(bus.read_byte(0x8000), Some(0x00));
    assert_eq!(bus.read_byte(0x8FFF), Some(0x00));
    assert_eq!(bus.read_byte(0x9000), Some(0x00));
    assert_eq!(bus.read_byte(0x9FFF), Some(0x00));
}

#[test]
fn test_vram_read_write() {
    let mut bus = Bus::default();

    for (addr, value) in [
        (0x8000, 0x11),
        (0x8FFF, 0x22),
        (0x9000, 0x33),
        (0x9FFF, 0x44),
    ] {
        assert_eq!(bus.write_byte(addr, value), Some(()));
        assert_eq!(bus.read_byte(addr), Some(value));
    }

    // Each address must retain its own value.
    assert_eq!(bus.read_byte(0x8000), Some(0x11));
    assert_eq!(bus.read_byte(0x8FFF), Some(0x22));
    assert_eq!(bus.read_byte(0x9000), Some(0x33));
    assert_eq!(bus.read_byte(0x9FFF), Some(0x44));

    // Overwriting one address must not affect another.
    assert_eq!(bus.write_byte(0x8000, 0xAA), Some(()));

    assert_eq!(bus.read_byte(0x8000), Some(0xAA));
    assert_eq!(bus.read_byte(0x9FFF), Some(0x44));
}

#[test]
fn test_oam_default_values() {
    let bus = Bus::default();

    assert_eq!(bus.read_byte(0xFE00), Some(0x00));
    assert_eq!(bus.read_byte(0xFE4F), Some(0x00));
    assert_eq!(bus.read_byte(0xFE9F), Some(0x00));
}

#[test]
fn test_oam_read_write() {
    let mut bus = Bus::default();

    for (addr, value) in [
        (0xFE00, 0x12),
        (0xFE01, 0x34),
        (0xFE4F, 0x56),
        (0xFE9F, 0x78),
    ] {
        assert_eq!(bus.write_byte(addr, value), Some(()));
        assert_eq!(bus.read_byte(addr), Some(value));
    }

    // The last valid OAM address must remain writable.
    assert_eq!(bus.write_byte(0xFE9F, 0xAB), Some(()));

    assert_eq!(bus.read_byte(0xFE9F), Some(0xAB));
    assert_eq!(bus.read_byte(0xFE00), Some(0x12));
}

#[test]
fn test_vram_oam_memory_isolation() {
    let mut bus = Bus::default();

    // Write different values to each memory region.
    assert_eq!(bus.write_byte(0x8000, 0x11), Some(()));
    assert_eq!(bus.write_byte(0xFE00, 0x22), Some(()));
    assert_eq!(bus.write_byte(0xC000, 0x33), Some(()));
    assert_eq!(bus.write_byte(0xFF80, 0x44), Some(()));

    assert_eq!(bus.read_byte(0x8000), Some(0x11));
    assert_eq!(bus.read_byte(0xFE00), Some(0x22));
    assert_eq!(bus.read_byte(0xC000), Some(0x33));
    assert_eq!(bus.read_byte(0xFF80), Some(0x44));

    // Modifying VRAM must not affect OAM or WRAM.
    assert_eq!(bus.write_byte(0x8000, 0xAA), Some(()));

    assert_eq!(bus.read_byte(0xFE00), Some(0x22));
    assert_eq!(bus.read_byte(0xC000), Some(0x33));

    // Modifying OAM must not affect VRAM or HRAM.
    assert_eq!(bus.write_byte(0xFE00, 0xBB), Some(()));

    assert_eq!(bus.read_byte(0x8000), Some(0xAA));
    assert_eq!(bus.read_byte(0xFF80), Some(0x44));
}

#[test]
fn test_unusable_memory_access() {
    let mut bus = Bus::default();

    // The address immediately before the unusable area
    // belongs to OAM and must remain accessible.
    assert_eq!(bus.write_byte(0xFE9F, 0x42), Some(()));
    assert_eq!(bus.read_byte(0xFE9F), Some(0x42));

    // Unusable reads return a fixed value; writes are ignored.
    for addr in [0xFEA0, 0xFEB0, 0xFEFF] {
        assert_eq!(bus.read_byte(addr), Some(0xFF));
        assert_eq!(bus.write_byte(addr, 0x99), Some(()));
        assert_eq!(bus.read_byte(addr), Some(0xFF));
    }

    // Ignored writes must not modify the last OAM byte.
    assert_eq!(bus.read_byte(0xFE9F), Some(0x42));
}

#[test]
fn test_unsupported_regions() {
    let mut bus = Bus::default();

    // ROM-only cartridges have no external RAM.
    for addr in [0xA000, 0xBFFF] {
        assert_eq!(bus.read_byte(addr), None);
        assert_eq!(bus.write_byte(addr, 0x42), Some(()));
    }

    // Unimplemented I/O reads return FF and writes have no effect.
    for addr in [0xFF03, 0xFF7E, 0xFF7F] {
        assert_eq!(bus.read_byte(addr), Some(0xFF));
        assert_eq!(bus.write_byte(addr, 0x42), Some(()));
        assert_eq!(bus.read_byte(addr), Some(0xFF));
    }
}

#[test]
fn test_interrupt_registers_read_write() {
    let mut bus = Bus::default();

    assert_eq!(bus.read_byte(0xFFFF), Some(0));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xE0));

    assert_eq!(bus.write_byte(0xFFFF, 0x1F), Some(()));
    assert_eq!(bus.write_byte(0xFF0F, 0x15), Some(()));

    assert_eq!(bus.read_byte(0xFFFF), Some(0x1F));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xF5));

    // The registers must remain independent.
    assert_eq!(bus.write_byte(0xFFFF, 0x03), Some(()));

    assert_eq!(bus.read_byte(0xFFFF), Some(0x03));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xF5));
}

#[test]
fn test_all_region_boundaries() {
    for (start, end) in REGIONS {
        assert_eq!(get_region(start), (start, end));
        assert_eq!(get_region(end), (start, end));
    }
}

// Create a Bus with a synthetic ROM-only cartridge.
fn bus_with_rom(rom: Vec<u8>) -> Bus {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.gb");

    std::fs::write(&path, rom).unwrap();

    let car = Cartridge::load(path.to_str().unwrap()).unwrap();

    Bus {
        car,
        wram: [0; 8192],
        hram: [0; 127],
        iereg: 0x00,
        ifreg: 0x00,
        ppu: PixelProcessingUnit::default(),
        timer: Timer::default(),
        dma: DirectMemoryAccess::default(),
        joy: Joypad::default(),
        serial: Serial::default(),
        apu: AudioProccesingUnit::default(),
    }
}

// Create valid 32 KiB ROM-only cartridge data.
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

    let bus = bus_with_rom(rom);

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

    assert_eq!(bus.write_byte(0x4000, 0xFF), Some(()));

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

    // First VRAM address is mapped separately from ROM.
    assert_eq!(bus.read_byte(0x8000), Some(0x00));

    assert_eq!(bus.write_byte(0x8000, 0xBB), Some(()));

    assert_eq!(bus.read_byte(0x8000), Some(0xBB));
    assert_eq!(bus.read_byte(0x7FFF), Some(0xAA));

    // Cartridge RAM is not implemented yet.
    assert_eq!(bus.read_byte(0xA000), None);
}

#[test]
fn test_lcdc_register_read_write() {
    let mut bus = Bus::default();

    // lcdc.0 starts disabled.
    assert_eq!(bus.read_byte(0xFF40), Some(0x00));

    // Enable LCD and configure its control bits.
    assert_eq!(bus.write_byte(0xFF40, 0x91), Some(()));
    assert_eq!(bus.read_byte(0xFF40), Some(0x91));

    // Verify that all eight bits can be written.
    assert_eq!(bus.write_byte(0xFF40, 0xFF), Some(()));
    assert_eq!(bus.read_byte(0xFF40), Some(0xFF));

    // Disable LCD.
    assert_eq!(bus.write_byte(0xFF40, 0x00), Some(()));
    assert_eq!(bus.read_byte(0xFF40), Some(0x00));
}

#[test]
fn test_stat_register_read_write() {
    let mut bus = Bus::default();

    // Bit 7 reads as 1, and LY matches LYC at startup.
    assert_eq!(bus.read_byte(0xFF41), Some(0x84));

    // Only bits 3-6 are writable.
    assert_eq!(bus.write_byte(0xFF41, 0xFF), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0xFC));

    assert_eq!(bus.write_byte(0xFF41, 0x00), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0x84));

    for bit in 3..=6 {
        let value = 1u8 << bit;

        assert_eq!(bus.write_byte(0xFF41, value), Some(()));
        assert_eq!(bus.read_byte(0xFF41), Some(0x84 | value));
    }

    // CPU writes cannot change the mode or coincidence bits.
    assert_eq!(bus.write_byte(0xFF41, 0x07), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0x84));

    // Enabling the LCD starts the PPU in mode 0.
    assert_eq!(bus.write_byte(0xFF40, 0x80), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0x84));

    assert_eq!(bus.write_byte(0xFF41, 0x78), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0xFC));
}

#[test]
fn test_lcdcenable_initializes_ppu_mode() {
    let mut bus = Bus::default();

    assert_eq!(bus.read_byte(0xFF40), Some(0x00));
    assert_eq!(bus.read_byte(0xFF44), Some(0x00));
    assert_eq!(bus.read_byte(0xFF41), Some(0x84));

    assert_eq!(bus.write_byte(0xFF40, 0x91), Some(()));

    assert_eq!(bus.read_byte(0xFF40), Some(0x91));
    assert_eq!(bus.ppu.ly, 0);
    assert_eq!(bus.ppu.t, 4);
    assert_eq!(bus.read_byte(0xFF41), Some(0x84));
}

#[test]
fn test_lcdcwrites_while_enabled_preserve_timing() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF40, 0x80);

    bus.ppu.tick(700);

    assert_eq!(bus.ppu.ly, 1);
    assert_eq!(bus.ppu.t, 248);
    assert_eq!(bus.ppu.stat & 0x03, 3);

    // Changing other lcdc.0 bits must not restart the PPU.
    assert_eq!(bus.write_byte(0xFF40, 0x91), Some(()));

    assert_eq!(bus.read_byte(0xFF40), Some(0x91));
    assert_eq!(bus.ppu.ly, 1);
    assert_eq!(bus.ppu.t, 248);
    assert_eq!(bus.ppu.stat & 0x03, 3);
}

#[test]
fn test_lcdc_disable_resets_timing_without_clearing_memory() {
    let mut bus = Bus::default();

    bus.write_byte(0x8000, 0xAB);
    bus.write_byte(0xFE00, 0xCD);
    bus.write_byte(0xFF47, 0xE4);
    bus.write_byte(0xFF40, 0x80);

    bus.ppu.tick(700);

    assert_eq!(bus.ppu.ly, 1);
    assert_eq!(bus.ppu.t, 248);

    // Disabling the LCD resets timing and enters mode 0.
    assert_eq!(bus.write_byte(0xFF40, 0x00), Some(()));

    assert_eq!(bus.ppu.ly, 0);
    assert_eq!(bus.ppu.t, 0);
    assert_eq!(bus.ppu.stat & 0x03, 0);
    assert_eq!(bus.ppu.stat & 0x04, 0);

    // Disabled LCD must not advance.
    assert_eq!(bus.ppu.tick(1000), 0x00);
    assert_eq!(bus.ppu.ly, 0);
    assert_eq!(bus.ppu.t, 0);

    // Disabling the LCD must not erase video memory or palettes.
    assert_eq!(bus.read_byte(0x8000), Some(0xAB));
    assert_eq!(bus.read_byte(0xFE00), Some(0xCD));
    assert_eq!(bus.read_byte(0xFF47), Some(0xE4));

    // Enabling it again starts in mode 0.
    assert_eq!(bus.write_byte(0xFF40, 0x80), Some(()));
    assert_eq!(bus.ppu.stat & 0x03, 0);
}

#[test]
fn test_stat_irq_on_enabling_oam_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF40, 0x80);
    bus.ppu.tick(456);

    assert_eq!(bus.ifreg & 0x02, 0);

    // The PPU is in mode 2, so enabling its interrupt raises STAT.
    assert_eq!(bus.write_byte(0xFF41, 0x20), Some(()));
    assert_eq!(bus.ifreg & 0x02, 0x02);

    // Clear IF while the shared STAT signal remains high.
    bus.write_byte(0xFF0F, 0x00);

    // Repeating the same write must not trigger another interrupt.
    bus.write_byte(0xFF41, 0x20);
    assert_eq!(bus.ifreg & 0x02, 0);

    // Disable the source to lower the STAT interrupt line.
    bus.write_byte(0xFF41, 0x00);
    assert_eq!(bus.ifreg & 0x02, 0);

    // Enabling it again creates a new rising edge.
    bus.write_byte(0xFF41, 0x20);
    assert_eq!(bus.ifreg & 0x02, 0x02);
}

#[test]
fn test_stat_irq_on_lyc_write_creating_coincidence() {
    let mut bus = Bus::default();

    // Start with LY != LYC.
    bus.write_byte(0xFF45, 0x01);
    bus.write_byte(0xFF40, 0x80);
    bus.write_byte(0xFF41, 0x40);

    assert_eq!(bus.ppu.ly, 0);
    assert_eq!(bus.ppu.lyc, 1);
    assert_eq!(bus.ppu.stat & 0x04, 0);
    assert_eq!(bus.ifreg & 0x02, 0);

    // Writing LYC = LY activates the coincidence condition.
    assert_eq!(bus.write_byte(0xFF45, 0x00), Some(()));

    assert_eq!(bus.ppu.stat & 0x04, 0x04);
    assert_eq!(bus.ifreg & 0x02, 0x02);

    // The same coincidence must not trigger repeatedly.
    bus.write_byte(0xFF0F, 0x00);
    bus.write_byte(0xFF45, 0x00);

    assert_eq!(bus.ifreg & 0x02, 0);

    // Break the coincidence, then restore it.
    bus.write_byte(0xFF45, 0x01);

    assert_eq!(bus.ppu.stat & 0x04, 0);
    assert_eq!(bus.ifreg & 0x02, 0);

    bus.write_byte(0xFF45, 0x00);

    assert_eq!(bus.ppu.stat & 0x04, 0x04);
    assert_eq!(bus.ifreg & 0x02, 0x02);
}

#[test]
fn test_stat_irq_on_enabling_existing_lyc_coincidence() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF40, 0x80);

    // LY and LYC already match, but the source is disabled.
    assert_eq!(bus.ppu.ly, 0);
    assert_eq!(bus.ppu.lyc, 0);
    assert_eq!(bus.ifreg & 0x02, 0);

    // Enabling the coincidence source creates a rising edge.
    assert_eq!(bus.write_byte(0xFF41, 0x40), Some(()));
    assert_eq!(bus.ifreg & 0x02, 0x02);

    bus.write_byte(0xFF0F, 0x00);
    bus.write_byte(0xFF41, 0x40);

    assert_eq!(bus.ifreg & 0x02, 0);
}

#[test]
fn test_stat_irq_shared_line_does_not_retrigger_between_sources() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF40, 0x80);
    bus.ppu.tick(456);
    bus.write_byte(0xFF45, 1);

    // Coincidence raises the shared STAT interrupt line.
    bus.write_byte(0xFF41, 0x40);
    assert_eq!(bus.ifreg & 0x02, 0x02);

    bus.write_byte(0xFF0F, 0x00);

    // Enable mode 2 while coincidence remains active.
    bus.write_byte(0xFF41, 0x60);
    assert_eq!(bus.ifreg & 0x02, 0);

    // Disable coincidence, but mode 2 keeps the shared line high.
    bus.write_byte(0xFF41, 0x20);
    assert_eq!(bus.ifreg & 0x02, 0);

    // Disable all sources, then enable mode 2 again.
    bus.write_byte(0xFF41, 0x00);
    bus.write_byte(0xFF41, 0x20);

    assert_eq!(bus.ifreg & 0x02, 0x02);
}

#[test]
fn test_stat_irq_lcd_disable_and_reenable() {
    let mut bus = Bus::default();

    // No mode 2 interrupt while LCD is off or on the startup line.
    bus.write_byte(0xFF41, 0x20);
    assert_eq!(bus.ifreg & 0x02, 0);
    assert_eq!(bus.write_byte(0xFF40, 0x80), Some(()));
    assert_eq!(bus.ifreg & 0x02, 0);
    bus.ifreg |= bus.ppu.tick(452);
    assert_eq!(bus.ifreg & 0x02, 0x02);

    // Writing LCDC while enabled must not retrigger STAT.
    bus.write_byte(0xFF0F, 0x14);
    bus.write_byte(0xFF40, 0x91);
    assert_eq!(bus.ifreg, 0x14);

    // LCD off does not advance the PPU or request a new interrupt.
    bus.write_byte(0xFF40, 0x00);
    assert_eq!(bus.ppu.tick(1000), 0);
    assert_eq!(bus.ifreg, 0x14);

    // The next normal scanline requests STAT; other IF bits survive.
    bus.write_byte(0xFF40, 0x80);
    assert_eq!(bus.ifreg, 0x14);
    bus.ifreg |= bus.ppu.tick(452);
    assert_eq!(bus.ifreg, 0x16);
}

#[test]
fn test_ppu_scroll_registers_read_write() {
    let mut bus = Bus::default();

    // Both registers start at zero.
    assert_eq!(bus.read_byte(0xFF42), Some(0x00));
    assert_eq!(bus.read_byte(0xFF43), Some(0x00));

    // SCY and SCX can be written independently.
    assert_eq!(bus.write_byte(0xFF42, 0x42), Some(()));
    assert_eq!(bus.write_byte(0xFF43, 0x85), Some(()));

    assert_eq!(bus.read_byte(0xFF42), Some(0x42));
    assert_eq!(bus.read_byte(0xFF43), Some(0x85));

    // Verify that all eight bits are writable.
    assert_eq!(bus.write_byte(0xFF42, 0xFF), Some(()));
    assert_eq!(bus.read_byte(0xFF42), Some(0xFF));
    assert_eq!(bus.read_byte(0xFF43), Some(0x85));

    // Resetting SCX must not modify SCY.
    assert_eq!(bus.write_byte(0xFF43, 0x00), Some(()));

    assert_eq!(bus.read_byte(0xFF42), Some(0xFF));
    assert_eq!(bus.read_byte(0xFF43), Some(0x00));
}

#[test]
fn test_ly_register_read_only() {
    let mut bus = Bus::default();

    // LY starts at scanline zero.
    assert_eq!(bus.read_byte(0xFF44), Some(0x00));

    // CPU writes to LY must be ignored.
    assert_eq!(bus.write_byte(0xFF44, 0x42), Some(()));
    assert_eq!(bus.read_byte(0xFF44), Some(0x00));

    assert_eq!(bus.write_byte(0xFF44, 0xFF), Some(()));
    assert_eq!(bus.read_byte(0xFF44), Some(0x00));
}

#[test]
fn test_lyc_register_read_write() {
    let mut bus = Bus::default();

    assert_eq!(bus.read_byte(0xFF45), Some(0x00));

    assert_eq!(bus.write_byte(0xFF45, 0x42), Some(()));
    assert_eq!(bus.read_byte(0xFF45), Some(0x42));

    assert_eq!(bus.write_byte(0xFF45, 0xFF), Some(()));
    assert_eq!(bus.read_byte(0xFF45), Some(0xFF));

    assert_eq!(bus.write_byte(0xFF45, 0x00), Some(()));
    assert_eq!(bus.read_byte(0xFF45), Some(0x00));
}

#[test]
fn test_lyc_comparison_updates_stat() {
    let mut bus = Bus::default();

    // LY and LYC both start at zero.
    // STAT bit 2 must therefore be set.
    assert_eq!(bus.read_byte(0xFF41), Some(0x84));

    bus.write_byte(0xFF40, 0x80);

    // LY != LYC: clear the coincidence flag.
    assert_eq!(bus.write_byte(0xFF45, 0x42), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0x80));

    // Enable all writable STAT interrupt bits.
    assert_eq!(bus.write_byte(0xFF41, 0x78), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0xF8));

    // LY == LYC: set the coincidence flag.
    assert_eq!(bus.write_byte(0xFF45, 0x00), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0xFC));

    // Changing LYC must clear only bit 2.
    assert_eq!(bus.write_byte(0xFF45, 0x01), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0xF8));

    // CPU writes to LY must not affect the comparison.
    assert_eq!(bus.write_byte(0xFF44, 0x01), Some(()));
    assert_eq!(bus.read_byte(0xFF44), Some(0x00));
    assert_eq!(bus.read_byte(0xFF41), Some(0xF8));

    // Restore equality.
    assert_eq!(bus.write_byte(0xFF45, 0x00), Some(()));
    assert_eq!(bus.read_byte(0xFF41), Some(0xFC));
}

use super::Bus;
use super::joy::Button;

#[test]
fn joypad_default_register() {
    let bus = Bus::default();

    assert_eq!(bus.read_byte(0xFF00), Some(0xFF));
}

#[test]
fn joypad_select_directions() {
    let mut bus = Bus::default();

    assert_eq!(bus.write_byte(0xFF00, 0x20), Some(()));
    assert_eq!(bus.read_byte(0xFF00), Some(0xEF));
}

#[test]
fn joypad_select_buttons() {
    let mut bus = Bus::default();

    assert_eq!(bus.write_byte(0xFF00, 0x10), Some(()));
    assert_eq!(bus.read_byte(0xFF00), Some(0xDF));
}

#[test]
fn joypad_select_both_groups() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF00, 0x00);

    assert_eq!(bus.read_byte(0xFF00), Some(0xCF));
}

#[test]
fn joypad_write_ignores_read_only_bits() {
    let mut bus = Bus::default();

    for value in 0u8..=255 {
        bus.write_byte(0xFF00, value);

        assert_eq!(bus.read_byte(0xFF00), Some(0xCF | (value & 0x30)));
    }
}

#[test]
fn joypad_press_updates_register() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF00, 0x10);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xDE));
}

#[test]
fn joypad_release_updates_register() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF00, 0x10);
    bus.press_button(Button::A);
    bus.release_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xDF));
}

#[test]
fn joypad_press_requests_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF0F, 0x00);
    bus.write_byte(0xFF00, 0x10);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF0F), Some(0xF0));
}

#[test]
fn joypad_interrupt_preserves_other_interrupts() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF0F, 0x0F);
    bus.write_byte(0xFF00, 0x10);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF0F), Some(0xFF));
}

#[test]
fn joypad_unselected_button_does_not_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF0F, 0x00);
    bus.write_byte(0xFF00, 0x20);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xEF));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xE0));
}

#[test]
fn joypad_press_without_selection_does_not_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF0F, 0x00);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xFF));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xE0));
}

#[test]
fn joypad_selection_requests_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF0F, 0x00);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF0F), Some(0xE0));

    bus.write_byte(0xFF00, 0x10);

    assert_eq!(bus.read_byte(0xFF00), Some(0xDE));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xF0));
}

#[test]
fn joypad_selection_interrupt_preserves_other_flags() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF0F, 0x05);
    bus.press_button(Button::Right);
    bus.write_byte(0xFF00, 0x20);

    assert_eq!(bus.read_byte(0xFF00), Some(0xEE));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xF5));
}

#[test]
fn joypad_release_does_not_request_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF00, 0x10);
    bus.press_button(Button::A);

    bus.write_byte(0xFF0F, 0x00);
    bus.release_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xDF));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xE0));
}

#[test]
fn joypad_release_preserves_pending_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF0F, 0x00);
    bus.write_byte(0xFF00, 0x10);
    bus.press_button(Button::A);
    bus.release_button(Button::A);

    assert_eq!(bus.read_byte(0xFF0F), Some(0xF0));
}

#[test]
fn joypad_repeated_press_does_not_request_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF00, 0x10);
    bus.press_button(Button::A);

    bus.write_byte(0xFF0F, 0x00);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xDE));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xE0));
}

#[test]
fn joypad_repress_requests_new_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF00, 0x10);
    bus.press_button(Button::A);

    bus.write_byte(0xFF0F, 0x00);
    bus.release_button(Button::A);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF0F), Some(0xF0));
}

#[test]
fn joypad_shared_line_does_not_request_second_interrupt() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF00, 0x00);
    bus.press_button(Button::Right);

    bus.write_byte(0xFF0F, 0x00);
    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xCE));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xE0));

    bus.release_button(Button::Right);

    assert_eq!(bus.read_byte(0xFF00), Some(0xCE));

    bus.release_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xCF));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xE0));
}

#[test]
fn joypad_input_is_independent_of_dma() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF0F, 0x00);
    bus.write_byte(0xFF00, 0x10);

    // Start OAM DMA.
    bus.write_byte(0xFF46, 0xC0);

    bus.press_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xDE));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xF0));

    bus.release_button(Button::A);

    assert_eq!(bus.read_byte(0xFF00), Some(0xDF));
    assert_eq!(bus.read_byte(0xFF0F), Some(0xF0));
}

#[test]
fn joypad_input_does_not_advance_hardware_cycles() {
    let mut bus = Bus::default();

    bus.write_byte(0xFF00, 0x10);

    let div_before = bus.timer.div;
    let tima_before = bus.timer.tima.0;
    let ly_before = bus.ppu.ly;
    let stat_before = bus.ppu.stat;

    bus.press_button(Button::A);
    bus.release_button(Button::A);

    assert_eq!(bus.timer.div, div_before);
    assert_eq!(bus.timer.tima.0, tima_before);
    assert_eq!(bus.ppu.ly, ly_before);
    assert_eq!(bus.ppu.stat, stat_before);
}

#[test]
fn post_boot_interrupts_and_memory_policy() {
    let bus = Bus::post(Cartridge::new());
    assert_eq!(bus.ifreg, 1);
    assert_eq!(bus.read_byte(0xFF0F), Some(0xE1));
    assert_eq!(bus.read_byte(0xFFFF), Some(0));
    // Deterministic emulator policy, not a hardware power-up guarantee.
    assert!(bus.wram.iter().all(|&b| b == 0));
    assert!(bus.hram.iter().all(|&b| b == 0));
    assert!(!bus.dma.is_active());
}

#[test]
fn post_boot_timer_registers() {
    let bus = Bus::post(Cartridge::new());
    assert_eq!(bus.timer.div, 0xABC8);
    assert_eq!(bus.timer.tima, (0, None, false));
    assert_eq!(bus.timer.tma, 0);
    assert_eq!(bus.timer.tac, 0);
    assert!(!bus.timer.signal());
    for (addr, expected) in [(0xFF04, 0xAB), (0xFF05, 0), (0xFF06, 0), (0xFF07, 0xF8)] {
        assert_eq!(bus.read_byte(addr), Some(expected), "{addr:04X}");
    }
}

#[test]
fn post_boot_joypad_and_serial() {
    let mut bus = Bus::post(Cartridge::new());
    assert_eq!(bus.read_byte(0xFF00), Some(0xCF));
    assert_eq!(bus.read_byte(0xFF01), Some(0));
    assert_eq!(bus.read_byte(0xFF02), Some(0x7E));
    assert_eq!(bus.serial.tick(4096), 0);
    assert!(bus.serial.take_output().is_empty());
    assert_eq!(bus.ifreg, 1);
}

#[test]
fn post_boot_ppu_registers() {
    let mut bus = Bus::post(Cartridge::new());
    for (addr, expected) in [
        (0xFF40, 0x91),
        (0xFF41, 0x85),
        (0xFF42, 0),
        (0xFF43, 0),
        (0xFF44, 0),
        (0xFF45, 0),
        (0xFF47, 0xFC),
        (0xFF48, 0xFF),
        (0xFF49, 0xFF),
        (0xFF4A, 0),
        (0xFF4B, 0),
    ] {
        assert_eq!(bus.read_byte(addr), Some(expected), "{addr:04X}");
    }
    assert!(!bus.ppu.take_frame_ready());
    assert!(!bus.ppu.stat_irq);
}

#[test]
fn post_boot_apu_registers() {
    let bus = Bus::post(Cartridge::new());
    let expected = [
        0x80, 0xBF, 0xF3, 0xFF, 0xBF, 0xFF, 0x3F, 0x00, 0xFF, 0xBF, 0x7F, 0xFF, 0x9F, 0xFF, 0xBF,
        0xFF, 0xFF, 0x00, 0x00, 0xBF, 0x77, 0xF3, 0xF1,
    ];
    for (offset, value) in expected.into_iter().enumerate() {
        let addr = 0xFF10 + offset as u16;
        assert_eq!(bus.read_byte(addr), Some(value), "{addr:04X}");
    }
}

#[test]
fn post_boot_does_not_change_default() {
    let _post = Bus::post(Cartridge::new());
    let bus = Bus::default();
    for (addr, expected) in [
        (0xFF00, 0xFF),
        (0xFF04, 0),
        (0xFF0F, 0xE0),
        (0xFF26, 0x70),
        (0xFF40, 0),
        (0xFF47, 0),
        (0xFFFF, 0),
    ] {
        assert_eq!(bus.read_byte(addr), Some(expected), "{addr:04X}");
    }
    assert_eq!(bus.timer.div, 0);
}
