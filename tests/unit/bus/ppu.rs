use super::{OBJ, Object, PixelProcessingUnit, SCREEN_HEIGHT, SCREEN_WIDTH};

fn enabled_ppu() -> PixelProcessingUnit {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x80;
    ppu
}

#[test]
fn test_ppu_stays_idle_when_lcd_is_disabled() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.tick(1000);

    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.ly, 0);
    assert_eq!(ppu.stat, 0x04);

    ppu.lcdc.0 = 0x80;
    ppu.tick(500);

    assert_eq!(ppu.t, 44);
    assert_eq!(ppu.ly, 1);

    let stat = ppu.stat;

    ppu.lcdc.0 = 0x00;
    ppu.tick(1000);

    assert_eq!(ppu.t, 44);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat, stat);
}

#[test]
fn test_ppu_visible_scanline_mode_boundaries() {
    let mut ppu = enabled_ppu();
    ppu.tick(0);
    assert_eq!(ppu.stat & 3, 0);
    ppu.tick(4);
    assert_eq!(ppu.stat & 3, 2);
    ppu.tick(77);
    assert_eq!(ppu.t, 81);
    assert_eq!(ppu.stat & 3, 2);
    ppu.tick(1);
    assert_eq!(ppu.stat & 3, 3);
    ppu.tick(170);
    assert_eq!(ppu.t, 252);
    assert_eq!(ppu.stat & 3, 3);
    ppu.tick(1);
    assert_eq!(ppu.t, 253);
    assert_eq!(ppu.stat & 3, 0);
    ppu.tick(203);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 3, 0);
    ppu.tick(4);
    assert_eq!(ppu.stat & 3, 2);
}

#[test]
fn test_ppu_advances_multiple_scanlines_and_preserves_remaining_cycles() {
    let mut ppu = enabled_ppu();

    ppu.tick(1000);

    // 1000 = 2 * 456 + 88.
    assert_eq!(ppu.ly, 2);
    assert_eq!(ppu.t, 88);
    assert_eq!(ppu.stat & 0x03, 3);

    ppu.tick(400);

    // 88 + 400 = 456 + 32.
    assert_eq!(ppu.ly, 3);
    assert_eq!(ppu.t, 32);
    assert_eq!(ppu.stat & 0x03, 2);
}

#[test]
fn test_ppu_enters_vblank_at_scanline_144() {
    let mut ppu = enabled_ppu();

    ppu.ly = 143;
    ppu.t = 455;

    ppu.tick(1);

    assert_eq!(ppu.ly, 144);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 1);

    ppu.tick(456);

    assert_eq!(ppu.ly, 145);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 1);

    // The PPU remains in VBlank throughout the scanline.
    ppu.tick(80);

    assert_eq!(ppu.ly, 145);
    assert_eq!(ppu.t, 80);
    assert_eq!(ppu.stat & 0x03, 1);
}

#[test]
fn test_ppu_wraps_to_scanline_zero_after_vblank() {
    let mut ppu = enabled_ppu();

    ppu.ly = 153;
    ppu.t = 455;

    ppu.tick(1);

    assert_eq!(ppu.ly, 0);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 0);

    // LY and LYC are both zero after wrapping.
    assert_eq!(ppu.stat & 0x04, 0x04);
}

#[test]
fn test_ppu_updates_lyc_coincidence_when_ly_changes() {
    let mut ppu = enabled_ppu();

    ppu.set_lyc(2);

    assert_eq!(ppu.ly, 0);
    assert_eq!(ppu.lyc, 2);
    assert_eq!(ppu.stat & 0x04, 0);

    ppu.tick(456);

    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat & 0x04, 0);

    ppu.tick(456);

    assert_eq!(ppu.ly, 2);
    assert_eq!(ppu.stat & 0x04, 0);
    ppu.tick(4);
    assert_eq!(ppu.stat & 0x04, 0x04);

    ppu.tick(452);

    assert_eq!(ppu.ly, 3);
    assert_eq!(ppu.stat & 0x04, 0);
}

#[test]
fn test_ppu_preserves_stat_interrupt_enable_bits() {
    let mut ppu = enabled_ppu();

    // Enable all STAT interrupt sources.
    ppu.stat |= 0x78;

    ppu.tick(82);

    assert_eq!(ppu.stat & 0x78, 0x78);
    assert_eq!(ppu.stat & 0x03, 3);
    assert_eq!(ppu.stat & 0x04, 0x04);

    ppu.tick(171);

    assert_eq!(ppu.stat & 0x78, 0x78);
    assert_eq!(ppu.stat & 0x03, 0);

    ppu.tick(203);

    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat & 0x78, 0x78);
    assert_eq!(ppu.stat & 0x03, 0);
    assert_eq!(ppu.stat & 0x04, 0);
}

#[test]
fn test_ppu_handles_large_cycle_increments_without_overflow() {
    let mut ppu = enabled_ppu();

    ppu.t = 400;

    ppu.tick(u16::MAX);

    // 400 + 65535 = 144 * 456 + 271.
    assert_eq!(ppu.ly, 144);
    assert_eq!(ppu.t, 271);
    assert_eq!(ppu.stat & 0x03, 1);
    assert_eq!(ppu.stat & 0x04, 0);
}

#[test]
fn test_stat_irq_triggers_on_hblank_entry() {
    let mut ppu = enabled_ppu();

    // Enable the mode 0 (HBlank) interrupt.
    ppu.stat |= 0x08;

    ppu.tick(251);
    assert_eq!(ppu.stat & 0x03, 3);

    // STAT IRQ precedes the visible HBlank transition.
    assert_eq!(ppu.tick(1), 0x02);
    assert_eq!(ppu.t, 252);
    assert_eq!(ppu.stat & 0x03, 3);
    assert_eq!(ppu.tick(1), 0);
    assert_eq!(ppu.stat & 3, 0);

    // Remaining in HBlank must not retrigger the interrupt.
    assert_eq!(ppu.tick(100), 0x00);
    assert_eq!(ppu.tick(0), 0x00);

    // Advance to the next scanline.
    assert_eq!(ppu.tick(103), 0x00);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat & 0x03, 0);

    // Entering HBlank again must trigger another interrupt.
    assert_eq!(ppu.tick(253), 0x02);
    assert_eq!(ppu.stat & 0x03, 0);
}

#[test]
fn test_stat_irq_triggers_on_oam_scan_entry() {
    let mut ppu = enabled_ppu();

    // Enable the mode 2 (OAM Scan) interrupt.
    ppu.stat |= 0x20;

    // Mode 2 IRQ precedes the visible mode.
    assert_eq!(ppu.tick(0), 0x02);
    assert_eq!(ppu.stat & 0x03, 0);

    // Staying in mode 2 must not retrigger.
    assert_eq!(ppu.tick(40), 0x00);

    // Leave mode 2.
    assert_eq!(ppu.tick(42), 0x00);
    assert_eq!(ppu.stat & 0x03, 3);

    // The next scanline begins with a mode 2 IRQ.
    assert_eq!(ppu.tick(374), 0x02);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 0);
}

#[test]
fn test_stat_irq_triggers_on_vblank_entry() {
    let mut ppu = enabled_ppu();

    // Enable the mode 1 (VBlank) STAT interrupt.
    ppu.stat |= 0x10;

    ppu.ly = 143;
    ppu.t = 455;

    // Entering scanline 144 triggers both VBlank and STAT.
    assert_eq!(ppu.tick(1), 0x03);
    assert_eq!(ppu.ly, 144);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 1);

    // Remaining in VBlank must not trigger either interrupt again.
    assert_eq!(ppu.tick(456), 0x00);
    assert_eq!(ppu.ly, 145);
    assert_eq!(ppu.stat & 0x03, 1);
}

#[test]
fn test_stat_irq_triggers_on_lyc_coincidence() {
    let mut ppu = enabled_ppu();

    ppu.set_lyc(2);

    // Enable the LY == LYC STAT interrupt.
    ppu.stat |= 0x40;

    assert_eq!(ppu.tick(456), 0x00);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat & 0x04, 0);

    // LY reaches LYC.
    assert_eq!(ppu.tick(456), 0);
    assert_eq!(ppu.stat & 4, 0);
    assert_eq!(ppu.tick(4), 2);
    assert_eq!(ppu.ly, 2);
    assert_eq!(ppu.stat & 0x04, 0x04);

    // Coincidence remains active throughout the scanline.
    assert_eq!(ppu.tick(76), 0x00);
    assert_eq!(ppu.tick(172), 0x00);

    // LY changes, clearing the coincidence flag.
    assert_eq!(ppu.tick(204), 0x00);
    assert_eq!(ppu.ly, 3);
    assert_eq!(ppu.stat & 0x04, 0);
}

#[test]
fn test_stat_irq_does_not_retrigger_while_shared_signal_stays_high() {
    let mut ppu = enabled_ppu();

    // Enable HBlank and LY == LYC interrupt sources.
    // LY and LYC both start at zero.
    ppu.stat |= 0x48;

    // Coincidence activates the shared STAT interrupt line.
    assert_eq!(ppu.tick(0), 0x02);

    // Entering mode 3 does not clear the coincidence condition.
    assert_eq!(ppu.tick(80), 0x00);

    // Entering HBlank must not retrigger because the
    // shared STAT interrupt line was already high.
    assert_eq!(ppu.tick(173), 0x00);
    assert_eq!(ppu.stat & 0x03, 0);

    // At the next scanline, LY no longer matches LYC.
    assert_eq!(ppu.tick(203), 0x00);
    assert_eq!(ppu.ly, 1);

    // The shared signal can rise again on the next HBlank.
    assert_eq!(ppu.tick(252), 0x02);
}

#[test]
fn test_stat_irq_detects_intermediate_mode_transitions() {
    let mut ppu = enabled_ppu();

    // Enable only the HBlank interrupt.
    ppu.stat |= 0x08;

    // A single call crosses modes 2, 3, 0, and returns to line-start mode 0.
    assert_eq!(ppu.tick(456), 0x02);

    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 0);

    // The final mode is not HBlank, but its interrupt
    // must not have been lost.
    assert_eq!(ppu.tick(456), 0x02);
    assert_eq!(ppu.ly, 2);
}

#[test]
fn test_ppu_combines_vblank_and_stat_requests() {
    let mut ppu = enabled_ppu();

    // Enable only the HBlank STAT interrupt.
    ppu.stat |= 0x08;

    ppu.ly = 143;
    ppu.t = 70;

    // Cross HBlank and then enter VBlank in one call.
    assert_eq!(ppu.tick(386), 0x03);

    assert_eq!(ppu.ly, 144);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 1);

    // Neither interrupt should be requested again.
    assert_eq!(ppu.tick(100), 0x00);
}

#[test]
fn test_stat_irq_stays_inactive_when_lcd_is_disabled() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.stat |= 0x40;
    assert_eq!(ppu.tick(1000), 0);
    assert!(ppu.set_lcdc(0x80));
    assert!(ppu.stat_irq);
    assert!(!ppu.set_lcdc(0));
    assert_eq!(ppu.tick(1000), 0);
    assert_eq!(ppu.t, 0);
    assert!(!ppu.stat_req());
    assert!(!ppu.set_lcdc(0x80)); // Coincidence did not acquire a new edge.
    ppu.set_lyc(1);
    assert!(!ppu.stat_req());
    ppu.set_lyc(0);
    assert!(ppu.stat_req());
}

#[test]
fn lcd_startup_skips_visible_oam_mode() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.stat |= 0x20;
    assert!(!ppu.set_lcdc(0x80));
    assert_eq!(ppu.t, 4);
    assert_eq!(ppu.stat & 3, 0);
    assert_eq!(ppu.tick(77), 0);
    assert_eq!(ppu.stat & 3, 0);
    assert_eq!(ppu.tick(1), 0);
    assert_eq!(ppu.stat & 3, 3);
    assert_eq!(ppu.tick(374), 2);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat & 3, 0);
}

#[test]
fn mode3_scroll_penalty_is_latched_at_entry() {
    for scroll in 0..8u8 {
        let mut ppu = enabled_ppu();
        ppu.scx = scroll;
        ppu.tick(82);
        assert_eq!(ppu.mode3_end, 254 + u16::from(scroll));
        ppu.scx = scroll ^ 7;
        ppu.tick(170 + u16::from(scroll));
        assert_eq!(ppu.stat & 3, 3);
        ppu.tick(1);
        assert_eq!(ppu.stat & 3, 0);
        assert!(!ppu.is_vram_accessible());
        ppu.tick(1);
        assert!(ppu.is_vram_accessible());
    }
}

#[test]
fn normal_line_read_write_access_has_distinct_boundaries() {
    let mut ppu = enabled_ppu();
    ppu.tick(0);
    assert!(!ppu.is_oam_accessible());
    assert!(ppu.is_oam_writable());
    ppu.tick(4);
    assert!(!ppu.is_oam_writable());
    ppu.tick(76);
    assert_eq!(ppu.stat & 3, 2);
    assert!(!ppu.is_oam_accessible());
    assert!(ppu.is_oam_writable());
    assert!(!ppu.is_vram_accessible());
    assert!(ppu.is_vram_writable());
    ppu.tick(2);
    assert!(!ppu.is_oam_writable());
    assert!(!ppu.is_vram_writable());
}

#[test]
fn mode2_stat_source_pulses_on_vblank_entry() {
    let mut ppu = enabled_ppu();
    ppu.stat |= 0x20;
    ppu.ly = 143;
    ppu.t = 455;
    assert_eq!(ppu.tick(1), 3);
    assert_eq!(ppu.stat & 3, 1);
    assert!(ppu.stat_irq);
    assert_eq!(ppu.tick(4), 0);
    assert!(!ppu.stat_irq);
}

use ux::u2;

// Tile decoding helpers

fn color_row(values: [u8; 8]) -> [u2; 8] {
    values.map(u2::new)
}

// Tile decoding tests

#[test]
fn tile_row_color_0() {
    let result = PixelProcessingUnit::decode_tile_row(0x00, 0x00);

    assert_eq!(result, [u2::new(0); 8]);
}

#[test]
fn tile_row_color_1() {
    let result = PixelProcessingUnit::decode_tile_row(0xFF, 0x00);

    assert_eq!(result, [u2::new(1); 8]);
}

#[test]
fn tile_row_color_2() {
    let result = PixelProcessingUnit::decode_tile_row(0x00, 0xFF);

    assert_eq!(result, [u2::new(2); 8]);
}

#[test]
fn tile_row_color_3() {
    let result = PixelProcessingUnit::decode_tile_row(0xFF, 0xFF);

    assert_eq!(result, [u2::new(3); 8]);
}

#[test]
fn tile_row_mixed_colors() {
    let result = PixelProcessingUnit::decode_tile_row(0b01010101, 0b00110011);

    assert_eq!(result, color_row([0, 1, 2, 3, 0, 1, 2, 3]));

    let result = PixelProcessingUnit::decode_tile_row(0b10101010, 0b11001100);

    assert_eq!(result, color_row([3, 2, 1, 0, 3, 2, 1, 0]));
}

#[test]
fn tile_row_bit_order() {
    for i in 0..8 {
        let mask: u8 = 0x80 >> i;

        let mut expected = [u2::new(0); 8];

        // Check the low bitplane.
        expected[i] = u2::new(1);

        assert_eq!(
            PixelProcessingUnit::decode_tile_row(mask, 0x00),
            expected,
            "Incorrect low bitplane position at pixel {}",
            i
        );

        // Check the high bitplane.
        expected[i] = u2::new(2);

        assert_eq!(
            PixelProcessingUnit::decode_tile_row(0x00, mask),
            expected,
            "Incorrect high bitplane position at pixel {}",
            i
        );

        // Check both bitplanes.
        expected[i] = u2::new(3);

        assert_eq!(
            PixelProcessingUnit::decode_tile_row(mask, mask),
            expected,
            "Incorrect combined color at pixel {}",
            i
        );
    }
}

#[test]
fn tile_address_unsigned() {
    let mut ppu = PixelProcessingUnit::default();

    // lcdc.0 bit 4 = 1: unsigned addressing.
    ppu.lcdc.0 = 0x10;

    let cases: [(u8, u16); 8] = [
        (0x00, 0x8000),
        (0x01, 0x8010),
        (0x02, 0x8020),
        (0x7F, 0x87F0),
        (0x80, 0x8800),
        (0x81, 0x8810),
        (0xFE, 0x8FE0),
        (0xFF, 0x8FF0),
    ];

    for (tile_id, expected) in cases {
        assert_eq!(
            ppu.tile_data_address(tile_id),
            expected,
            "Incorrect unsigned address for tile {:#04X}",
            tile_id
        );
    }

    // Verify every possible tile ID.
    for tile_id in 0..=u8::MAX {
        let address = ppu.tile_data_address(tile_id);

        assert!((0x8000..=0x8FF0).contains(&address));
        assert_eq!(address & 0x000F, 0);
    }
}

#[test]
fn tile_address_signed() {
    let mut ppu = PixelProcessingUnit::default();

    // lcdc.0 bit 4 = 0: signed addressing.
    ppu.lcdc.0 = 0x00;

    let cases: [(u8, u16); 8] = [
        (0x00, 0x9000),
        (0x01, 0x9010),
        (0x02, 0x9020),
        (0x7F, 0x97F0),
        (0x80, 0x8800),
        (0x81, 0x8810),
        (0xFE, 0x8FE0),
        (0xFF, 0x8FF0),
    ];

    for (tile_id, expected) in cases {
        assert_eq!(
            ppu.tile_data_address(tile_id),
            expected,
            "Incorrect signed address for tile {:#04X}",
            tile_id
        );
    }

    // Verify every possible tile ID.
    for tile_id in 0..=u8::MAX {
        let address = ppu.tile_data_address(tile_id);

        assert!((0x8800..=0x97F0).contains(&address));
        assert_eq!(address & 0x000F, 0);
    }
}

#[test]
fn tile_row_from_vram() {
    let mut ppu = PixelProcessingUnit::default();

    // Use unsigned addressing.
    ppu.lcdc.0 = 0x10;

    // Tile 5 starts at 0x8050.
    let index: usize = 0x0050;

    // Row 0: color 1.
    ppu.vram[index] = 0xFF;
    ppu.vram[index + 1] = 0x00;

    // Row 1: color 2.
    ppu.vram[index + 2] = 0x00;
    ppu.vram[index + 3] = 0xFF;

    // Row 2: color 3.
    ppu.vram[index + 4] = 0xFF;
    ppu.vram[index + 5] = 0xFF;

    // Row 3: mixed colors.
    ppu.vram[index + 6] = 0x55;
    ppu.vram[index + 7] = 0x33;

    // Row 7: check the last row of the tile.
    ppu.vram[index + 14] = 0x80;
    ppu.vram[index + 15] = 0x01;

    assert_eq!(ppu.get_tile_row(5, 0), [u2::new(1); 8]);
    assert_eq!(ppu.get_tile_row(5, 1), [u2::new(2); 8]);
    assert_eq!(ppu.get_tile_row(5, 2), [u2::new(3); 8]);

    assert_eq!(ppu.get_tile_row(5, 3), color_row([0, 1, 2, 3, 0, 1, 2, 3]));

    assert_eq!(ppu.get_tile_row(5, 4), [u2::new(0); 8]);
    assert_eq!(ppu.get_tile_row(5, 5), [u2::new(0); 8]);
    assert_eq!(ppu.get_tile_row(5, 6), [u2::new(0); 8]);

    assert_eq!(ppu.get_tile_row(5, 7), color_row([1, 0, 0, 0, 0, 0, 0, 2]));

    // Adjacent tiles must remain independent.
    assert_eq!(ppu.get_tile_row(4, 0), [u2::new(0); 8]);
    assert_eq!(ppu.get_tile_row(6, 0), [u2::new(0); 8]);

    // Switch to signed addressing.
    ppu.lcdc.0 = 0x00;

    // Tile 5 now starts at 0x9050.
    ppu.vram[0x1050] = 0x00;
    ppu.vram[0x1051] = 0xFF;

    assert_eq!(ppu.get_tile_row(5, 0), [u2::new(2); 8]);

    // Switch back to unsigned addressing.
    ppu.lcdc.0 = 0x10;

    assert_eq!(ppu.get_tile_row(5, 0), [u2::new(1); 8]);
}

#[test]
fn tile_row_last_tile() {
    let mut ppu = PixelProcessingUnit::default();

    // Unsigned addressing.
    ppu.lcdc.0 = 0x10;

    // Tile 255, row 7: addresses 0x8FFE and 0x8FFF.
    ppu.vram[0x0FFE] = 0x55;
    ppu.vram[0x0FFF] = 0x33;

    assert_eq!(
        ppu.get_tile_row(0xFF, 7),
        color_row([0, 1, 2, 3, 0, 1, 2, 3])
    );

    // Signed addressing.
    ppu.lcdc.0 = 0x00;

    // Tile -1 points to the same physical tile.
    assert_eq!(
        ppu.get_tile_row(0xFF, 7),
        color_row([0, 1, 2, 3, 0, 1, 2, 3])
    );

    // Tile 127, row 7: addresses 0x97FE and 0x97FF.
    // These are the last bytes of the tile data region.
    ppu.vram[0x17FE] = 0xAA;
    ppu.vram[0x17FF] = 0xCC;

    assert_eq!(
        ppu.get_tile_row(0x7F, 7),
        color_row([3, 2, 1, 0, 3, 2, 1, 0])
    );

    // Tile -128 starts at 0x8800.
    ppu.vram[0x0800] = 0xFF;
    ppu.vram[0x0801] = 0xFF;

    assert_eq!(ppu.get_tile_row(0x80, 0), [u2::new(3); 8]);
}

#[test]
fn framebuffer_dimensions() {
    let ppu = PixelProcessingUnit::default();

    assert_eq!(ppu.framebuffer.len(), 144);

    for row in &ppu.framebuffer {
        assert_eq!(row.len(), 160);
    }

    assert_eq!(SCREEN_WIDTH, 160);
    assert_eq!(SCREEN_HEIGHT, 144);
}

#[test]
fn framebuffer_default_values() {
    let ppu = PixelProcessingUnit::default();

    for y in 0..SCREEN_HEIGHT {
        for x in 0..SCREEN_WIDTH {
            assert_eq!(
                ppu.framebuffer[y][x],
                u2::new(0),
                "Unexpected pixel value at ({}, {})",
                x,
                y
            );
        }
    }
}

#[test]
fn framebuffer_pixel_independence() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.framebuffer[0][0] = u2::new(1);
    ppu.framebuffer[0][159] = u2::new(2);
    ppu.framebuffer[143][0] = u2::new(3);
    ppu.framebuffer[143][159] = u2::new(1);

    assert_eq!(ppu.framebuffer[0][0], u2::new(1));
    assert_eq!(ppu.framebuffer[0][159], u2::new(2));
    assert_eq!(ppu.framebuffer[143][0], u2::new(3));
    assert_eq!(ppu.framebuffer[143][159], u2::new(1));

    // Other pixels must remain unchanged.
    assert_eq!(ppu.framebuffer[0][1], u2::new(0));
    assert_eq!(ppu.framebuffer[1][0], u2::new(0));
    assert_eq!(ppu.framebuffer[72][80], u2::new(0));
}

#[test]
fn palette_identity() {
    const PALETTE: u8 = 0xE4;

    for color in 0..4 {
        assert_eq!(
            PixelProcessingUnit::apply_palette(PALETTE, u2::new(color)),
            u2::new(color)
        );
    }
}

#[test]
fn palette_inverted() {
    const PALETTE: u8 = 0x1B;

    for color in 0..4 {
        assert_eq!(
            PixelProcessingUnit::apply_palette(PALETTE, u2::new(color)),
            u2::new(3 - color)
        );
    }
}

#[test]
fn palette_uniform_shades() {
    let palettes: [(u8, u8); 4] = [
        (0x00, 0), // White
        (0x55, 1), // Light gray
        (0xAA, 2), // Dark gray
        (0xFF, 3), // Black
    ];

    for (palette, shade) in palettes {
        for color in 0..4 {
            assert_eq!(
                PixelProcessingUnit::apply_palette(palette, u2::new(color)),
                u2::new(shade),
                "Unexpected shade for palette {:#04X}, color {}",
                palette,
                color
            );
        }
    }
}

#[test]
fn palette_independent_color_mapping() {
    // Change one color mapping at a time.
    for target_color in 0..4u8 {
        for shade in 0..4u8 {
            let palette = shade << (target_color * 2);

            for color in 0..4u8 {
                let expected = if color == target_color { shade } else { 0 };

                assert_eq!(
                    PixelProcessingUnit::apply_palette(palette, u2::new(color)),
                    u2::new(expected),
                    "Unexpected mapping for color {}",
                    color
                );
            }
        }
    }
}

#[test]
fn palette_all_possible_values() {
    // Test every possible palette and color combination.
    for palette in 0..=u8::MAX {
        let expected = [
            palette % 4,
            (palette / 4) % 4,
            (palette / 16) % 4,
            (palette / 64) % 4,
        ];

        for color in 0..4u8 {
            assert_eq!(
                PixelProcessingUnit::apply_palette(palette, u2::new(color)),
                u2::new(expected[color as usize]),
                "Incorrect mapping for palette {:#04X}, color {}",
                palette,
                color
            );
        }
    }
}

#[test]
fn bg_tile_map_address_low() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x00;

    assert_eq!(ppu.bg_tile_map_address(), 0x9800);
}

#[test]
fn bg_tile_map_address_high() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x08;

    assert_eq!(ppu.bg_tile_map_address(), 0x9C00);
}

#[test]
fn bg_tile_id_map_low() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x00;

    ppu.vram[0x1800] = 0x12;
    ppu.vram[0x1843] = 0x34;
    ppu.vram[0x1BFF] = 0x56;

    let map = ppu.bg_tile_map_address();

    assert_eq!(ppu.get_tile_id(map, 0, 0), 0x12);
    assert_eq!(ppu.get_tile_id(map, 3, 2), 0x34);
    assert_eq!(ppu.get_tile_id(map, 31, 31), 0x56);
}

#[test]
fn bg_tile_id_map_high() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x08;

    ppu.vram[0x1C00] = 0x12;
    ppu.vram[0x1C43] = 0x34;
    ppu.vram[0x1FFF] = 0x56;

    let map = ppu.bg_tile_map_address();

    assert_eq!(ppu.get_tile_id(map, 0, 0), 0x12);
    assert_eq!(ppu.get_tile_id(map, 3, 2), 0x34);
    assert_eq!(ppu.get_tile_id(map, 31, 31), 0x56);
}

#[test]
fn bg_pixel_inside_tile() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x11;

    ppu.vram[0x1800] = 1;

    // Tile 1, row 3, column 2: color 3.
    ppu.vram[0x0016] = 0b00100000;
    ppu.vram[0x0017] = 0b00100000;

    let map = ppu.bg_tile_map_address();

    assert_eq!(ppu.get_tile_map_pixel(map, 2, 3), u2::new(3));
    assert_eq!(ppu.get_tile_map_pixel(map, 1, 3), u2::new(0));
    assert_eq!(ppu.get_tile_map_pixel(map, 2, 2), u2::new(0));
}

#[test]
fn bg_pixel_tile_boundaries() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x11;

    ppu.vram[0x1800] = 0;
    ppu.vram[0x1801] = 1;
    ppu.vram[0x1820] = 2;

    // Tile 0, row 0, column 7: color 1.
    ppu.vram[0x0000] = 0x01;

    // Tile 1, row 0, column 0: color 2.
    ppu.vram[0x0011] = 0x80;

    // Tile 2, row 0, column 0: color 3.
    ppu.vram[0x0020] = 0x80;
    ppu.vram[0x0021] = 0x80;

    let map = ppu.bg_tile_map_address();

    assert_eq!(ppu.get_tile_map_pixel(map, 7, 0), u2::new(1));
    assert_eq!(ppu.get_tile_map_pixel(map, 8, 0), u2::new(2));
    assert_eq!(ppu.get_tile_map_pixel(map, 0, 8), u2::new(3));
}

#[test]
fn bg_pixel_max_coordinates() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x19;

    ppu.vram[0x1FFF] = 1;

    // Tile 1, row 7, column 7: color 3.
    ppu.vram[0x001E] = 0x01;
    ppu.vram[0x001F] = 0x01;

    let map = ppu.bg_tile_map_address();

    assert_eq!(ppu.get_tile_map_pixel(map, 255, 255), u2::new(3));
}

#[test]
fn bg_pixel_signed_tile_addressing() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x01;

    // Tile ID -1 points to address 0x8FF0.
    ppu.vram[0x1800] = 0xFF;
    ppu.vram[0x0FF0] = 0x80;
    ppu.vram[0x0FF1] = 0x80;

    let map = ppu.bg_tile_map_address();

    assert_eq!(ppu.get_tile_map_pixel(map, 0, 0), u2::new(3));
    assert_eq!(ppu.get_tile_map_pixel(map, 1, 0), u2::new(0));
}

#[test]
fn bg_scanline_full_width() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x91;
    ppu.bgp = 0xE4;
    ppu.ly = 0;

    // Tile 0, row 0: all pixels have color 1.
    ppu.vram[0x0000] = 0xFF;

    ppu.render_bg_scanline();

    assert_eq!(ppu.framebuffer[0], [u2::new(1); SCREEN_WIDTH]);

    // Other scanlines must remain unchanged.
    assert_eq!(ppu.framebuffer[1], [u2::new(0); SCREEN_WIDTH]);
}

#[test]
fn bg_scanline_palette_mapping() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x91;
    ppu.bgp = 0x1B;

    // Raw color 1 becomes shade 2.
    ppu.vram[0x0000] = 0xFF;

    ppu.render_bg_scanline();

    assert_eq!(ppu.framebuffer[0], [u2::new(2); SCREEN_WIDTH]);
}

#[test]
fn bg_scanline_horizontal_scroll() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x91;
    ppu.bgp = 0xE4;
    ppu.scx = 7;

    ppu.vram[0x1800] = 0;
    ppu.vram[0x1801] = 1;

    // Tile 0: last pixel has color 1.
    ppu.vram[0x0000] = 0x01;

    // Tile 1: first pixel has color 2.
    ppu.vram[0x0011] = 0x80;

    ppu.render_bg_scanline();

    assert_eq!(ppu.framebuffer[0][0], u2::new(1));
    assert_eq!(ppu.framebuffer[0][1], u2::new(2));
    assert_eq!(ppu.framebuffer[0][2], u2::new(0));
}

#[test]
fn bg_scanline_vertical_scroll() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x91;
    ppu.bgp = 0xE4;
    ppu.ly = 5;
    ppu.scy = 6;

    // Background Y = 11: tile row 1, local row 3.
    ppu.vram[0x1820] = 1;
    ppu.vram[0x0016] = 0xFF;
    ppu.vram[0x0017] = 0xFF;

    ppu.render_bg_scanline();

    for x in 0..8 {
        assert_eq!(ppu.framebuffer[5][x], u2::new(3));
    }

    assert_eq!(ppu.framebuffer[5][8], u2::new(0));
    assert_eq!(ppu.framebuffer[4][0], u2::new(0));
}

#[test]
fn bg_scanline_scroll_wrapping() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x91;
    ppu.bgp = 0xE4;

    ppu.scx = 255;
    ppu.scy = 255;
    ppu.ly = 1;

    // Background Y wraps from 256 to 0.
    // Screen X 0 points to background X 255.
    // Screen X 1 points to background X 0.
    ppu.vram[0x181F] = 1;
    ppu.vram[0x1800] = 2;

    // Tile 1, last pixel: color 1.
    ppu.vram[0x0010] = 0x01;

    // Tile 2, first pixel: color 2.
    ppu.vram[0x0021] = 0x80;

    ppu.render_bg_scanline();

    assert_eq!(ppu.framebuffer[1][0], u2::new(1));
    assert_eq!(ppu.framebuffer[1][1], u2::new(2));
    assert_eq!(ppu.framebuffer[1][2], u2::new(0));
}

#[test]
fn bg_scanline_disabled() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x90;
    ppu.bgp = 0xFF;
    ppu.ly = 10;

    ppu.framebuffer[10].fill(u2::new(3));
    ppu.framebuffer[11].fill(u2::new(2));

    ppu.render_bg_scanline();

    // Disabled background must be white regardless of BGP.
    assert_eq!(ppu.framebuffer[10], [u2::new(0); SCREEN_WIDTH]);

    assert_eq!(ppu.framebuffer[11], [u2::new(2); SCREEN_WIDTH]);
}

#[test]
fn bg_render_at_mode3_end() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.set_lcdc(0x91);
    ppu.bgp = 0xE4;
    ppu.vram[0x0000] = 0xFF;

    ppu.tick(248);

    assert_eq!(ppu.stat & 0x03, 3);
    assert_eq!(ppu.framebuffer[0][0], u2::new(0));

    ppu.tick(1);

    assert_eq!(ppu.stat & 0x03, 0);
    assert_eq!(ppu.framebuffer[0][0], u2::new(1));

    // Changing the palette during HBlank must not
    // cause the current scanline to be rendered again.
    ppu.bgp = 0xFF;
    ppu.tick(4);

    assert_eq!(ppu.framebuffer[0][0], u2::new(1));
}

#[test]
fn bg_render_multiple_scanlines_and_vblank() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.set_lcdc(0x91);
    ppu.bgp = 0xE4;

    // Tile 0, row 0: color 1.
    ppu.vram[0x0000] = 0xFF;

    // Tile 0, row 1: color 2.
    ppu.vram[0x0003] = 0xFF;

    // Tile 0, row 2: color 3.
    ppu.vram[0x0004] = 0xFF;
    ppu.vram[0x0005] = 0xFF;

    ppu.tick(456 * 2 + 249);

    assert_eq!(ppu.ly, 2);
    assert_eq!(ppu.t, 253);

    assert_eq!(ppu.framebuffer[0], [u2::new(1); SCREEN_WIDTH]);

    assert_eq!(ppu.framebuffer[1], [u2::new(2); SCREEN_WIDTH]);

    assert_eq!(ppu.framebuffer[2], [u2::new(3); SCREEN_WIDTH]);

    assert_eq!(ppu.framebuffer[3], [u2::new(0); SCREEN_WIDTH]);

    // Enter VBlank.
    ppu.tick(456 * 142 - 253);

    assert_eq!(ppu.ly, 144);
    assert_eq!(ppu.stat & 0x03, 1);

    let previous_frame = ppu.framebuffer;

    // Rendering during VBlank must not change the framebuffer.
    for ly in 144..=153 {
        ppu.ly = ly;
        ppu.render_bg_scanline();
    }

    ppu.ly = 144;
    ppu.tick(456 * 9);

    assert_eq!(ppu.framebuffer, previous_frame);
}

#[test]
fn window_tile_map_address_low() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x00;

    assert_eq!(ppu.window_tile_map_address(), 0x9800);
}

#[test]
fn window_tile_map_address_high() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x40;

    assert_eq!(ppu.window_tile_map_address(), 0x9C00);
}

#[test]
fn window_tile_map_independent_from_background() {
    let mut ppu = PixelProcessingUnit::default();

    for lcdc in 0..=u8::MAX {
        ppu.lcdc.0 = lcdc;

        let bg_expected = if lcdc & 0x08 == 0 { 0x9800 } else { 0x9C00 };

        let window_expected = if lcdc & 0x40 == 0 { 0x9800 } else { 0x9C00 };

        assert_eq!(ppu.bg_tile_map_address(), bg_expected);
        assert_eq!(ppu.window_tile_map_address(), window_expected);
    }
}

#[test]
fn window_default_state() {
    let ppu = PixelProcessingUnit::default();

    assert_eq!(ppu.window, (0, false));
}

#[test]
fn window_render_disabled() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0x91;
    ppu.window = (0, true);
    ppu.wx = 7;

    ppu.framebuffer[0].fill(u2::new(2));

    ppu.render_window_scanline();

    assert_eq!(ppu.framebuffer[0], [u2::new(2); SCREEN_WIDTH]);

    assert_eq!(ppu.window.0, 0);
}

#[test]
fn window_render_background_disabled() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xB0;
    ppu.window = (0, true);
    ppu.wx = 7;

    ppu.framebuffer[0].fill(u2::new(2));

    ppu.render_window_scanline();

    assert_eq!(ppu.framebuffer[0], [u2::new(2); SCREEN_WIDTH]);

    assert_eq!(ppu.window.0, 0);
}

#[test]
fn window_render_y_not_triggered() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xB1;
    ppu.window = (0, false);
    ppu.wx = 7;

    ppu.framebuffer[0].fill(u2::new(2));

    ppu.render_window_scanline();

    assert_eq!(ppu.framebuffer[0], [u2::new(2); SCREEN_WIDTH]);

    assert_eq!(ppu.window, (0, false));
}

#[test]
fn window_render_full_width() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xB1;
    ppu.bgp = 0xE4;
    ppu.wx = 7;
    ppu.window = (0, true);

    // Tile 0, row 0: color 3.
    ppu.vram[0x0000] = 0xFF;
    ppu.vram[0x0001] = 0xFF;

    ppu.render_window_scanline();

    assert_eq!(ppu.framebuffer[0], [u2::new(3); SCREEN_WIDTH]);

    assert_eq!(ppu.framebuffer[1], [u2::new(0); SCREEN_WIDTH]);

    assert_eq!(ppu.window.0, 1);
}

#[test]
fn window_render_horizontal_position() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xB1;
    ppu.bgp = 0xE4;
    ppu.wx = 67;
    ppu.window = (0, true);

    ppu.framebuffer[0].fill(u2::new(1));

    // Window tile: color 3.
    ppu.vram[0x0000] = 0xFF;
    ppu.vram[0x0001] = 0xFF;

    ppu.render_window_scanline();

    for x in 0..60 {
        assert_eq!(ppu.framebuffer[0][x], u2::new(1));
    }

    for x in 60..SCREEN_WIDTH {
        assert_eq!(ppu.framebuffer[0][x], u2::new(3));
    }

    assert_eq!(ppu.window.0, 1);
}

#[test]
fn window_render_negative_x() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xB1;
    ppu.bgp = 0xE4;
    ppu.wx = 0;
    ppu.window = (0, true);

    ppu.vram[0x1800] = 0;
    ppu.vram[0x1801] = 1;

    // Tile 0, column 7: color 1.
    ppu.vram[0x0000] = 0x01;

    // Tile 1, column 0: color 2.
    ppu.vram[0x0011] = 0x80;

    ppu.render_window_scanline();

    // WX = 0 places the window at screen X = -7.
    assert_eq!(ppu.framebuffer[0][0], u2::new(1));
    assert_eq!(ppu.framebuffer[0][1], u2::new(2));
    assert_eq!(ppu.framebuffer[0][2], u2::new(0));

    assert_eq!(ppu.window.0, 1);
}

#[test]
fn window_render_rightmost_pixel() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xB1;
    ppu.bgp = 0xE4;
    ppu.wx = 166;
    ppu.window = (0, true);

    // Tile 0, column 0: color 3.
    ppu.vram[0x0000] = 0x80;
    ppu.vram[0x0001] = 0x80;

    ppu.render_window_scanline();

    for x in 0..159 {
        assert_eq!(ppu.framebuffer[0][x], u2::new(0));
    }

    assert_eq!(ppu.framebuffer[0][159], u2::new(3));
    assert_eq!(ppu.window.0, 1);
}

#[test]
fn window_render_outside_screen() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xB1;
    ppu.bgp = 0xE4;
    ppu.window = (0, true);

    ppu.framebuffer[0].fill(u2::new(2));

    for wx in 167..=255 {
        ppu.wx = wx;

        ppu.render_window_scanline();

        assert_eq!(ppu.framebuffer[0], [u2::new(2); SCREEN_WIDTH]);

        assert_eq!(ppu.window.0, 0);
    }
}

#[test]
fn window_render_internal_coordinates_and_palette() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xF1;
    ppu.bgp = 0x1B;
    ppu.wx = 7;
    ppu.wy = 30;
    ppu.ly = 40;

    // Window coordinates must ignore background scrolling.
    ppu.scx = 100;
    ppu.scy = 200;

    // Window internal Y = 3.
    ppu.window = (3, true);

    // Select tile 1 from the high window tile map.
    ppu.vram[0x1C00] = 1;

    // Tile 1, row 3, column 0: raw color 1.
    ppu.vram[0x0016] = 0x80;

    ppu.render_window_scanline();

    // Palette 0x1B maps color 1 to shade 2.
    assert_eq!(ppu.framebuffer[40][0], u2::new(2));

    // Raw color 0 maps to shade 3.
    assert_eq!(ppu.framebuffer[40][1], u2::new(3));

    assert_eq!(ppu.window.0, 4);
}

#[test]
fn window_line_counter_pause_and_resume() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.lcdc.0 = 0xB1;
    ppu.bgp = 0xE4;
    ppu.wx = 7;
    ppu.window = (0, true);

    // Tile 0, row 0: color 1.
    ppu.vram[0x0000] = 0xFF;

    // Tile 0, row 1: color 2.
    ppu.vram[0x0003] = 0xFF;

    // Render the first window line.
    ppu.ly = 0;
    ppu.render_window_scanline();

    assert_eq!(ppu.window.0, 1);
    assert_eq!(ppu.framebuffer[0][0], u2::new(1));

    // Disable the window.
    ppu.ly = 1;
    ppu.lcdc.0 &= !0x20;

    ppu.render_window_scanline();

    assert_eq!(ppu.window.0, 1);

    // Move the window outside the screen.
    ppu.ly = 2;
    ppu.lcdc.0 |= 0x20;
    ppu.wx = 167;

    ppu.render_window_scanline();

    assert_eq!(ppu.window.0, 1);

    // Restore visibility.
    ppu.ly = 3;
    ppu.wx = 7;

    ppu.render_window_scanline();

    assert_eq!(ppu.framebuffer[3][0], u2::new(2));
    assert_eq!(ppu.window.0, 2);
}

#[test]
fn window_y_trigger_at_mode2_start() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.wy = 2;
    ppu.set_lcdc(0xB1);

    assert_eq!(ppu.window, (0, false));

    ppu.tick(452);

    assert_eq!(ppu.ly, 1);
    assert!(!ppu.window.1);

    ppu.tick(456);

    assert_eq!(ppu.ly, 2);
    assert_eq!(ppu.t, 0);
    assert!(ppu.window.1);

    // Changing WY must not clear the trigger.
    ppu.wy = 100;
    ppu.tick(4);

    assert!(ppu.window.1);
}

#[test]
fn window_render_after_background() {
    let mut ppu = PixelProcessingUnit::default();

    // BG map: 0x9800.
    // Window map: 0x9C00.
    ppu.set_lcdc(0xF1);

    ppu.bgp = 0xE4;
    ppu.wx = 67;
    ppu.wy = 0;

    // Background uses tile 0.
    // Window uses tile 1.
    ppu.vram[0x1C00..0x2000].fill(1);

    // Background tile: color 1.
    ppu.vram[0x0000] = 0xFF;

    // Window tile: color 2.
    ppu.vram[0x0011] = 0xFF;

    ppu.tick(248);

    assert_eq!(ppu.window.0, 0);
    assert_eq!(ppu.framebuffer[0][60], u2::new(0));

    ppu.tick(1);

    assert_eq!(ppu.stat & 0x03, 0);
    assert_eq!(ppu.framebuffer[0][59], u2::new(1));
    assert_eq!(ppu.framebuffer[0][60], u2::new(2));
    assert_eq!(ppu.framebuffer[0][159], u2::new(2));

    assert_eq!(ppu.window.0, 1);

    // HBlank must not render the window again.
    ppu.tick(4);

    assert_eq!(ppu.window.0, 1);
}

#[test]
fn window_reset_on_lcd_toggle() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.set_lcdc(0xB1);
    ppu.window = (42, true);

    ppu.set_lcdc(0x31);

    assert_eq!(ppu.window, (0, false));

    ppu.set_lcdc(0xB1);

    // LY matches WY at LCD enable.
    assert_eq!(ppu.window, (0, true));
}

#[test]
fn window_vblank_and_frame_reset() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.set_lcdc(0xB1);
    ppu.wy = 10;
    ppu.ly = 144;
    ppu.t = 0;
    ppu.window = (42, true);

    let previous_frame = ppu.framebuffer;

    // Direct rendering during VBlank must do nothing.
    for ly in 144..=153 {
        ppu.ly = ly;
        ppu.render_window_scanline();

        assert_eq!(ppu.window, (42, true));
    }

    // Process nine VBlank scanlines.
    ppu.ly = 144;
    ppu.tick(456 * 9);

    assert_eq!(ppu.ly, 153);
    assert_eq!(ppu.window, (42, true));
    assert_eq!(ppu.framebuffer, previous_frame);

    // Start the next frame.
    ppu.tick(456);

    assert_eq!(ppu.ly, 0);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.window, (0, false));
}

fn write_test_object(
    ppu: &mut PixelProcessingUnit,
    index: usize,
    y: u8,
    x: u8,
    tile_id: u8,
    flags: u8,
) {
    let offset = index * 4;

    ppu.oam[offset] = y;
    ppu.oam[offset + 1] = x;
    ppu.oam[offset + 2] = tile_id;
    ppu.oam[offset + 3] = flags;
}

fn write_object_tile_row(ppu: &mut PixelProcessingUnit, tile_id: u8, row: u8, low: u8, high: u8) {
    let offset = tile_id as usize * 16 + row as usize * 2;

    ppu.vram[offset] = low;
    ppu.vram[offset + 1] = high;
}

fn prepare_object_ppu() -> PixelProcessingUnit {
    let mut ppu = PixelProcessingUnit::default();

    ppu.set_lcdc(0x93);
    ppu.bgp = 0xE4;
    ppu.obp0 = 0xE4;
    ppu.obp1 = 0xE4;

    ppu
}

#[test]
fn obj_default_state() {
    let ppu = PixelProcessingUnit::default();

    assert_eq!(ppu.objects.0.len(), 10);
    assert_eq!(ppu.objects.1, 0);

    for obj in &ppu.objects.0 {
        assert_eq!(obj.y, 0);
        assert_eq!(obj.x, 0);
        assert_eq!(obj.tile_id, 0);
        assert_eq!(obj.flags, 0);
    }

    assert_eq!(ppu.bg_color_indices, [u2::new(0); SCREEN_WIDTH]);
}

#[test]
fn obj_read_first_object() {
    let mut ppu = PixelProcessingUnit::default();

    write_test_object(&mut ppu, 0, 20, 30, 40, 0xA0);

    let obj = ppu.get_object(0);

    assert_eq!(obj.y, 20);
    assert_eq!(obj.x, 30);
    assert_eq!(obj.tile_id, 40);
    assert_eq!(obj.flags, 0xA0);
}

#[test]
fn obj_read_all_oam_entries() {
    let mut ppu = PixelProcessingUnit::default();

    for i in 0..160 {
        ppu.oam[i] = i as u8;
    }

    for i in 0..40 {
        let obj = ppu.get_object(i);
        let offset = (i * 4) as u8;

        assert_eq!(obj.y, offset);
        assert_eq!(obj.x, offset + 1);
        assert_eq!(obj.tile_id, offset + 2);
        assert_eq!(obj.flags, offset + 3);
    }
}

#[test]
fn obj_height_lcdc_selection() {
    let mut ppu = PixelProcessingUnit::default();

    for lcdc in 0..=u8::MAX {
        ppu.lcdc.0 = lcdc;

        let expected = if lcdc & 0x04 == 0 { 8 } else { 16 };

        assert_eq!(ppu.object_height(), expected);
    }
}

#[test]
fn obj_scanline_intersection_8x8() {
    let mut ppu = PixelProcessingUnit::default();

    let obj = Object {
        y: 56,
        x: 30,
        tile_id: 0,
        flags: 0,
    };

    for ly in 0..144u8 {
        ppu.ly = ly;

        let expected = (40..48).contains(&ly);

        assert_eq!(
            ppu.is_object_on_scanline(&obj),
            expected,
            "Unexpected intersection at LY={}",
            ly
        );
    }
}

#[test]
fn obj_scanline_intersection_8x16() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc.0 = 0x04;

    let obj = Object {
        y: 56,
        x: 30,
        tile_id: 0,
        flags: 0,
    };

    for ly in 0..144u8 {
        ppu.ly = ly;

        let expected = (40..56).contains(&ly);

        assert_eq!(ppu.is_object_on_scanline(&obj), expected);
    }
}

#[test]
fn obj_scanline_negative_vertical_position() {
    let mut ppu = PixelProcessingUnit::default();

    let obj = Object {
        y: 12,
        x: 8,
        tile_id: 0,
        flags: 0,
    };

    // Screen Y = -4.
    // Visible scanlines: 0..4.
    for ly in 0..144u8 {
        ppu.ly = ly;

        assert_eq!(ppu.is_object_on_scanline(&obj), ly < 4);
    }
}

#[test]
fn obj_selection_maximum_ten() {
    let mut ppu = prepare_object_ppu();

    for i in 0..40 {
        write_test_object(&mut ppu, i, 16, 100 - i as u8, i as u8, 0);
    }

    ppu.select_objects();

    assert_eq!(ppu.objects.1, 10);

    // Selection must preserve OAM order, not X priority.
    for i in 0..10 {
        assert_eq!(ppu.objects.0[i].tile_id, i as u8);
    }

    // Sorting must not include objects outside the selection.
    ppu.sort_objects();

    for i in 0..10 {
        assert_eq!(ppu.objects.0[i].tile_id, (9 - i) as u8);
    }
}

#[test]
fn obj_selection_ignores_horizontal_position() {
    let mut ppu = prepare_object_ppu();

    write_test_object(&mut ppu, 0, 16, 0, 1, 0);
    write_test_object(&mut ppu, 1, 16, 255, 2, 0);
    write_test_object(&mut ppu, 2, 16, 8, 3, 0);

    ppu.select_objects();

    assert_eq!(ppu.objects.1, 3);

    assert_eq!(ppu.objects.0[0].tile_id, 1);
    assert_eq!(ppu.objects.0[1].tile_id, 2);
    assert_eq!(ppu.objects.0[2].tile_id, 3);
}

#[test]
fn obj_selection_resets_between_scanlines() {
    let mut ppu = prepare_object_ppu();

    write_test_object(&mut ppu, 0, 16, 8, 1, 0);
    write_test_object(&mut ppu, 1, 24, 8, 2, 0);

    ppu.ly = 0;
    ppu.select_objects();

    assert_eq!(ppu.objects.1, 1);
    assert_eq!(ppu.objects.0[0].tile_id, 1);

    ppu.ly = 8;
    ppu.select_objects();

    assert_eq!(ppu.objects.1, 1);
    assert_eq!(ppu.objects.0[0].tile_id, 2);

    ppu.ly = 16;
    ppu.select_objects();

    assert_eq!(ppu.objects.1, 0);
}
#[test]
fn obj_tile_address_independent_of_lcdc() {
    let mut ppu = PixelProcessingUnit::default();

    for lcdc in [0x00, 0x10] {
        ppu.lcdc.0 = lcdc;

        for tile_id in 0..=u8::MAX {
            assert_eq!(
                ppu.object_tile_data_address(tile_id),
                0x8000 + tile_id as u16 * 16
            );
        }
    }
}

#[test]
fn obj_tile_row_decoding() {
    let mut ppu = PixelProcessingUnit::default();

    write_object_tile_row(&mut ppu, 255, 7, 0b01010101, 0b00110011);

    assert_eq!(
        ppu.get_object_tile_row(255, 7),
        [0, 1, 2, 3, 0, 1, 2, 3].map(u2::new)
    );
}

#[test]
fn obj_row_8x8() {
    let mut ppu = prepare_object_ppu();

    let obj = Object {
        y: 56,
        x: 8,
        tile_id: 5,
        flags: 0,
    };

    ppu.ly = 43;

    write_object_tile_row(&mut ppu, 5, 3, 0xFF, 0x00);

    assert_eq!(ppu.get_object_row(&obj), [u2::new(1); 8]);
}

#[test]
fn obj_row_8x16_even_and_odd_tiles() {
    let mut ppu = prepare_object_ppu();
    ppu.lcdc.0 |= 0x04;

    write_object_tile_row(&mut ppu, 4, 0, 0xFF, 0x00);
    write_object_tile_row(&mut ppu, 4, 7, 0x00, 0xFF);
    write_object_tile_row(&mut ppu, 5, 0, 0xFF, 0xFF);
    write_object_tile_row(&mut ppu, 5, 7, 0xFF, 0x00);

    // Both tile IDs must select the same tile pair.
    for tile_id in [4, 5] {
        let obj = Object {
            y: 16,
            x: 8,
            tile_id,
            flags: 0,
        };

        for (ly, expected) in [(0, 1), (7, 2), (8, 3), (15, 1)] {
            ppu.ly = ly;

            assert_eq!(
                ppu.get_object_row(&obj),
                [u2::new(expected); 8],
                "Incorrect tile selection at LY={}",
                ly
            );
        }
    }
}

#[test]
fn obj_row_y_flip_8x8() {
    let mut ppu = prepare_object_ppu();

    let obj = Object {
        y: 16,
        x: 8,
        tile_id: 1,
        flags: 0x40,
    };

    write_object_tile_row(&mut ppu, 1, 0, 0xFF, 0x00);
    write_object_tile_row(&mut ppu, 1, 7, 0x00, 0xFF);

    ppu.ly = 0;

    assert_eq!(ppu.get_object_row(&obj), [u2::new(2); 8]);

    ppu.ly = 7;

    assert_eq!(ppu.get_object_row(&obj), [u2::new(1); 8]);
}

#[test]
fn obj_row_y_flip_8x16() {
    let mut ppu = prepare_object_ppu();
    ppu.lcdc.0 |= 0x04;

    let obj = Object {
        y: 16,
        x: 8,
        tile_id: 255,
        flags: 0x40,
    };

    write_object_tile_row(&mut ppu, 254, 0, 0xFF, 0x00);
    write_object_tile_row(&mut ppu, 254, 7, 0x00, 0xFF);
    write_object_tile_row(&mut ppu, 255, 0, 0xFF, 0xFF);
    write_object_tile_row(&mut ppu, 255, 7, 0xFF, 0x00);

    for (ly, expected) in [(0, 1), (7, 3), (8, 2), (15, 1)] {
        ppu.ly = ly;

        assert_eq!(ppu.get_object_row(&obj), [u2::new(expected); 8]);
    }
}

#[test]
fn obj_row_x_flip_and_combined_flips() {
    let mut ppu = prepare_object_ppu();

    let mut obj = Object {
        y: 16,
        x: 8,
        tile_id: 1,
        flags: 0x20,
    };

    write_object_tile_row(&mut ppu, 1, 0, 0b01010101, 0b00110011);

    assert_eq!(
        ppu.get_object_row(&obj),
        [3, 2, 1, 0, 3, 2, 1, 0].map(u2::new)
    );

    // Enable both X-Flip and Y-Flip.
    obj.flags = 0x60;

    write_object_tile_row(&mut ppu, 1, 7, 0b10000000, 0b01000000);

    assert_eq!(
        ppu.get_object_row(&obj),
        [0, 0, 0, 0, 0, 0, 2, 1].map(u2::new)
    );
}

#[test]
fn obj_palette_selection() {
    let mut ppu = prepare_object_ppu();

    ppu.obp0 = 0xE4;
    ppu.obp1 = 0x1B;

    let mut obj = Object::default();

    for flags in 0..=u8::MAX {
        obj.flags = flags;

        let expected = if flags & 0x10 == 0 { 0xE4 } else { 0x1B };

        assert_eq!(ppu.object_palette(&obj), expected);
    }
}

#[test]
fn obj_sort_by_x_coordinate() {
    let mut ppu = prepare_object_ppu();

    write_test_object(&mut ppu, 0, 16, 50, 1, 0);
    write_test_object(&mut ppu, 1, 16, 10, 2, 0);
    write_test_object(&mut ppu, 2, 16, 30, 3, 0);

    ppu.select_objects();
    ppu.sort_objects();

    assert_eq!(ppu.objects.1, 3);

    assert_eq!(ppu.objects.0[0].tile_id, 2);
    assert_eq!(ppu.objects.0[1].tile_id, 3);
    assert_eq!(ppu.objects.0[2].tile_id, 1);
}

#[test]
fn obj_sort_preserves_oam_order_on_equal_x() {
    let mut ppu = prepare_object_ppu();

    write_test_object(&mut ppu, 0, 16, 30, 1, 0);
    write_test_object(&mut ppu, 1, 16, 10, 2, 0);
    write_test_object(&mut ppu, 2, 16, 30, 3, 0);
    write_test_object(&mut ppu, 3, 16, 10, 4, 0);

    ppu.select_objects();
    ppu.sort_objects();

    let expected = [2, 4, 1, 3];

    for (i, tile_id) in expected.iter().enumerate() {
        assert_eq!(ppu.objects.0[i].tile_id, *tile_id);
    }
}

#[test]
fn obj_render_disabled() {
    let mut ppu = prepare_object_ppu();

    write_test_object(&mut ppu, 0, 16, 8, 1, 0);
    write_object_tile_row(&mut ppu, 1, 0, 0xFF, 0xFF);

    ppu.select_objects();
    ppu.sort_objects();

    ppu.lcdc.0 &= !0x02;
    ppu.framebuffer[0].fill(u2::new(1));

    ppu.render_object_scanline();

    assert_eq!(ppu.framebuffer[0], [u2::new(1); SCREEN_WIDTH]);
}

#[test]
fn obj_render_basic_and_palette_mapping() {
    let mut ppu = prepare_object_ppu();

    ppu.obp1 = 0x1B;

    // Screen X = 20.
    write_test_object(&mut ppu, 0, 16, 28, 1, 0x10);

    // Raw color 1 maps to shade 2.
    write_object_tile_row(&mut ppu, 1, 0, 0xFF, 0x00);

    ppu.select_objects();
    ppu.sort_objects();
    ppu.render_object_scanline();

    for x in 0..SCREEN_WIDTH {
        let expected = if (20..28).contains(&x) { 2 } else { 0 };

        assert_eq!(ppu.framebuffer[0][x], u2::new(expected));
    }

    assert_eq!(ppu.framebuffer[1], [u2::new(0); SCREEN_WIDTH]);
}

#[test]
fn obj_render_transparent_color_zero() {
    let mut ppu = prepare_object_ppu();

    // Palette maps all colors to black.
    ppu.obp0 = 0xFF;

    write_test_object(&mut ppu, 0, 16, 8, 1, 0);

    // First pixel: color 1.
    // Remaining pixels: transparent color 0.
    write_object_tile_row(&mut ppu, 1, 0, 0x80, 0x00);

    ppu.framebuffer[0].fill(u2::new(2));

    ppu.select_objects();
    ppu.sort_objects();
    ppu.render_object_scanline();

    assert_eq!(ppu.framebuffer[0][0], u2::new(3));

    for x in 1..SCREEN_WIDTH {
        assert_eq!(ppu.framebuffer[0][x], u2::new(2));
    }
}

#[test]
fn obj_render_horizontal_clipping() {
    let mut ppu = prepare_object_ppu();

    // Partially visible on the left.
    write_test_object(&mut ppu, 0, 16, 4, 1, 0);

    // Partially visible on the right.
    write_test_object(&mut ppu, 1, 16, 164, 2, 0);

    // Completely outside the visible screen.
    write_test_object(&mut ppu, 2, 16, 0, 3, 0);
    write_test_object(&mut ppu, 3, 16, 168, 3, 0);

    write_object_tile_row(&mut ppu, 1, 0, 0xFF, 0x00);
    write_object_tile_row(&mut ppu, 2, 0, 0x00, 0xFF);
    write_object_tile_row(&mut ppu, 3, 0, 0xFF, 0xFF);

    ppu.select_objects();
    ppu.sort_objects();
    ppu.render_object_scanline();

    assert_eq!(ppu.objects.1, 4);

    for x in 0..SCREEN_WIDTH {
        let expected = match x {
            0..=3 => 1,
            156..=159 => 2,
            _ => 0,
        };

        assert_eq!(
            ppu.framebuffer[0][x],
            u2::new(expected),
            "Incorrect pixel at X={}",
            x
        );
    }
}

#[test]
fn obj_priority_smaller_x_and_equal_x() {
    let mut ppu = prepare_object_ppu();

    // OBJ 0 has lower priority because of its larger X.
    write_test_object(&mut ppu, 0, 16, 12, 1, 0);

    // OBJ 1 and OBJ 2 share the same X.
    // OBJ 1 wins because it appears first in OAM.
    write_test_object(&mut ppu, 1, 16, 8, 2, 0);
    write_test_object(&mut ppu, 2, 16, 8, 3, 0);

    write_object_tile_row(&mut ppu, 1, 0, 0xFF, 0x00);
    write_object_tile_row(&mut ppu, 2, 0, 0x00, 0xFF);
    write_object_tile_row(&mut ppu, 3, 0, 0xFF, 0xFF);

    ppu.select_objects();
    ppu.sort_objects();
    ppu.render_object_scanline();

    for x in 0..SCREEN_WIDTH {
        let expected = match x {
            0..=7 => 2,
            8..=11 => 1,
            _ => 0,
        };

        assert_eq!(ppu.framebuffer[0][x], u2::new(expected));
    }
}

#[test]
fn obj_priority_transparent_and_hidden_pixels() {
    let mut ppu = prepare_object_ppu();

    // Higher-priority OBJ is behind BG.
    write_test_object(&mut ppu, 0, 16, 8, 1, 0x80);

    // Lower-priority OBJ is in front of BG.
    write_test_object(&mut ppu, 1, 16, 8, 2, 0);

    // Higher-priority OBJ:
    // X=0: transparent.
    // X=1: color 1.
    // X=2: color 1.
    write_object_tile_row(&mut ppu, 1, 0, 0x60, 0x00);

    // Lower-priority OBJ: color 3 everywhere.
    write_object_tile_row(&mut ppu, 2, 0, 0xFF, 0xFF);

    ppu.bg_color_indices[0] = u2::new(2);
    ppu.bg_color_indices[1] = u2::new(2);
    ppu.bg_color_indices[2] = u2::new(0);

    ppu.framebuffer[0][0] = u2::new(2);
    ppu.framebuffer[0][1] = u2::new(2);

    ppu.select_objects();
    ppu.sort_objects();
    ppu.render_object_scanline();

    // Transparent OBJ allows the lower-priority OBJ.
    assert_eq!(ppu.framebuffer[0][0], u2::new(3));

    // Hidden winning OBJ blocks the lower-priority OBJ.
    assert_eq!(ppu.framebuffer[0][1], u2::new(2));

    // Winning OBJ is visible over BG color 0.
    assert_eq!(ppu.framebuffer[0][2], u2::new(1));
}

#[test]
fn obj_priority_uses_raw_bg_and_window_colors() {
    let mut ppu = prepare_object_ppu();

    // Enable BG, Window and OBJ.
    // BG map: 0x9800.
    // Window map: 0x9C00.
    ppu.lcdc.0 = 0xF3;

    // Every BG color becomes white.
    ppu.bgp = 0x00;

    // Window starts at screen X=4.
    ppu.wx = 11;
    ppu.window = (0, true);

    // BG tile 0 has raw color 1.
    write_object_tile_row(&mut ppu, 0, 0, 0xFF, 0x00);

    // Window tile 1 has raw color 0.
    ppu.vram[0x1C00..0x2000].fill(1);

    // OBJ tile 2 has raw color 3.
    write_object_tile_row(&mut ppu, 2, 0, 0xFF, 0xFF);

    // OBJ is behind BG and Window.
    write_test_object(&mut ppu, 0, 16, 8, 2, 0x80);

    ppu.select_objects();
    ppu.sort_objects();

    ppu.render_bg_scanline();
    ppu.render_window_scanline();
    ppu.render_object_scanline();

    for x in 0..4 {
        assert_eq!(ppu.bg_color_indices[x], u2::new(1));
        assert_eq!(ppu.framebuffer[0][x], u2::new(0));
    }

    for x in 4..8 {
        assert_eq!(ppu.bg_color_indices[x], u2::new(0));
        assert_eq!(ppu.framebuffer[0][x], u2::new(3));
    }

    // Disabling BG must clear all previous raw indices.
    ppu.lcdc.0 &= !0x01;

    ppu.render_bg_scanline();
    ppu.render_window_scanline();
    ppu.render_object_scanline();

    assert_eq!(ppu.bg_color_indices, [u2::new(0); SCREEN_WIDTH]);

    for x in 0..8 {
        assert_eq!(ppu.framebuffer[0][x], u2::new(3));
    }
}

#[test]
fn obj_tick_selection_and_rendering() {
    let mut ppu = prepare_object_ppu();

    ppu.tick(452); // Skip the startup line without OAM scan.
    write_test_object(&mut ppu, 0, 17, 8, 1, 0);
    write_object_tile_row(&mut ppu, 1, 0, 0xFF, 0xFF);

    // Before the end of mode 2.
    ppu.tick(81);

    assert_eq!(ppu.objects.1, 0);
    assert_eq!(ppu.stat & 0x03, 2);

    // End of mode 2.
    ppu.tick(1);

    assert_eq!(ppu.objects.1, 1);
    assert_eq!(ppu.stat & 0x03, 3);

    // Before the end of mode 3.
    ppu.tick(181);

    assert_eq!(ppu.t, 263);
    assert_eq!(ppu.framebuffer[1][0], u2::new(0));

    // End of mode 3.
    ppu.tick(1);

    assert_eq!(ppu.t, 264);
    assert_eq!(ppu.stat & 0x03, 0);
    assert_eq!(ppu.framebuffer[1][0], u2::new(3));

    // HBlank must not render the scanline again.
    ppu.obp0 = 0x00;
    ppu.tick(4);

    assert_eq!(ppu.framebuffer[1][0], u2::new(3));
}

#[test]
fn obj_reset_on_lcd_toggle_and_vblank_protection() {
    let mut ppu = prepare_object_ppu();

    write_test_object(&mut ppu, 0, 16, 8, 1, 0);
    write_object_tile_row(&mut ppu, 1, 0, 0xFF, 0xFF);

    ppu.select_objects();

    assert_eq!(ppu.objects.1, 1);

    let previous_frame = ppu.framebuffer;

    for ly in 144..=153 {
        ppu.ly = ly;
        ppu.render_object_scanline();
    }

    assert_eq!(ppu.framebuffer, previous_frame);

    ppu.set_lcdc(0x13);

    assert_eq!(ppu.objects.1, 0);
    assert_eq!(ppu.ly, 0);
    assert_eq!(ppu.t, 0);

    ppu.set_lcdc(0x93);

    assert_eq!(ppu.objects.1, 0);
}

#[test]
fn obj_height_change_between_modes() {
    let mut ppu = prepare_object_ppu();

    // Enable 8x16 objects.
    ppu.lcdc.0 |= 0x04;

    ppu.ly = 12;

    // Tile ID 255 would overflow if an invalid second
    // tile were selected after switching to 8x8.
    write_test_object(&mut ppu, 0, 16, 8, 255, 0);

    ppu.select_objects();
    ppu.sort_objects();

    assert_eq!(ppu.objects.1, 1);

    // Switch to 8x8 before rendering.
    ppu.lcdc.0 &= !0x04;

    ppu.framebuffer[12].fill(u2::new(2));

    ppu.render_object_scanline();

    // The previously selected OBJ no longer intersects LY.
    assert_eq!(ppu.framebuffer[12], [u2::new(2); SCREEN_WIDTH]);
}

#[test]
fn framebuffer_getter() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.framebuffer[0][0] = u2::new(1);
    ppu.framebuffer[143][159] = u2::new(3);

    let framebuffer = ppu.get_framebuffer();

    assert_eq!(framebuffer.len(), SCREEN_HEIGHT);
    assert_eq!(framebuffer[0].len(), SCREEN_WIDTH);

    assert_eq!(framebuffer[0][0], u2::new(1));
    assert_eq!(framebuffer[143][159], u2::new(3));

    // The getter must return the original framebuffer.
    assert!(std::ptr::eq(framebuffer, &ppu.framebuffer));
}

#[test]
fn frame_ready_default_state() {
    let mut ppu = PixelProcessingUnit::default();

    assert!(!ppu.take_frame_ready());
}

#[test]
fn frame_ready_on_vblank_entry() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.set_lcdc(0x91);

    // Advance to one T-cycle before VBlank.
    ppu.tick(456 * 72);
    ppu.tick(456 * 72 - 5);

    assert_eq!(ppu.ly, 143);
    assert_eq!(ppu.t, 455);
    assert!(!ppu.take_frame_ready());

    let irq = ppu.tick(1);

    assert_eq!(ppu.ly, 144);
    assert_eq!(ppu.t, 0);
    assert_eq!(irq & 0x01, 0x01);
    assert!(ppu.take_frame_ready());
}

#[test]
fn frame_ready_consumed_once() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.set_lcdc(0x91);

    ppu.tick(456 * 72);
    ppu.tick(456 * 72);
    assert!(ppu.take_frame_ready());
    assert!(!ppu.take_frame_ready());
    assert!(!ppu.take_frame_ready());
}

#[test]
fn frame_ready_next_frame() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.set_lcdc(0x91);

    ppu.tick(456 * 72);
    ppu.tick(456 * 72);
    assert!(ppu.take_frame_ready());

    // Complete VBlank.
    ppu.tick(456 * 10);

    assert_eq!(ppu.ly, 0);
    assert!(!ppu.take_frame_ready());

    // Render the next frame.
    ppu.tick(456 * 72);
    ppu.tick(456 * 72);
    assert_eq!(ppu.ly, 144);
    assert!(ppu.take_frame_ready());
}

#[test]
fn frame_ready_persists_until_consumed() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.set_lcdc(0x91);

    ppu.tick(456 * 72);
    ppu.tick(456 * 72);
    // Leave VBlank without consuming the signal.
    ppu.tick(456 * 10);

    assert_eq!(ppu.ly, 0);
    assert!(ppu.take_frame_ready());
    assert!(!ppu.take_frame_ready());
}

#[test]
fn frame_ready_reset_on_lcd_toggle() {
    let mut ppu = PixelProcessingUnit::default();
    ppu.set_lcdc(0x91);

    ppu.tick(456 * 72);
    ppu.tick(456 * 72);
    assert!(ppu.ready);

    // Disable LCD.
    ppu.set_lcdc(0x11);

    assert!(!ppu.take_frame_ready());

    // LCD disabled must not generate new frames.
    ppu.tick(u16::MAX);

    assert!(!ppu.take_frame_ready());

    // Enable LCD again.
    ppu.set_lcdc(0x91);

    assert!(!ppu.take_frame_ready());

    ppu.tick(456 * 72);
    ppu.tick(456 * 72);
    assert!(ppu.take_frame_ready());
}

// OAM corruption regression tests.
fn corruption_pattern() -> [u8; 160] {
    std::array::from_fn(|i| (i as u8).wrapping_mul(73).wrapping_add(19))
}

fn corruption_ppu(dot: u16) -> PixelProcessingUnit {
    let mut ppu = enabled_ppu();
    ppu.oam = corruption_pattern();
    ppu.tick(dot);
    ppu
}

#[test]
fn oam_corruption_write() {
    let mut ppu = corruption_ppu(16);
    let mut expected = corruption_pattern();
    expected[32..40].copy_from_slice(&[0x2B, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

    ppu.oam_write_corruption(0xFEFF);

    assert_eq!(ppu.oam, expected);
}

#[test]
fn oam_corruption_read() {
    let mut ppu = corruption_ppu(16);
    let mut expected = corruption_pattern();
    expected[32..40].copy_from_slice(&[0xEB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

    ppu.oam_read_corruption(0xFE00);

    assert_eq!(ppu.oam, expected);
}

#[test]
fn oam_corruption_read_idu() {
    let mut ppu = corruption_ppu(16);
    let mut expected = corruption_pattern();
    expected[16..24].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
    expected[24..32].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
    expected[32..40].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

    ppu.oam_read_idu_corruption(0xFEA0);

    assert_eq!(ppu.oam, expected);
}

#[test]
fn oam_corruption_read_idu_early_row() {
    let mut ppu = corruption_ppu(12);
    let mut expected = corruption_pattern();
    expected[24..32].copy_from_slice(&[0xE3, 0xFC, 0x35, 0x7E, 0xC7, 0x10, 0x59, 0xA2]);

    ppu.oam_read_idu_corruption(0xFE00);

    assert_eq!(ppu.oam, expected);
}

#[test]
fn oam_corruption_read_idu_last_row() {
    let mut ppu = corruption_ppu(76);
    let mut expected = corruption_pattern();
    expected[152..160].copy_from_slice(&[0x63, 0xFC, 0xB5, 0xFE, 0x47, 0x90, 0xD9, 0x22]);

    ppu.oam_read_idu_corruption(0xFE00);

    assert_eq!(ppu.oam, expected);
}

#[test]
fn oam_corruption_write_first_eligible_row() {
    let mut ppu = corruption_ppu(4);
    let mut expected = corruption_pattern();
    expected[8..16].copy_from_slice(&[0x13, 0x84, 0xA5, 0xEE, 0x37, 0x80, 0xC9, 0x12]);

    ppu.oam_write_corruption(0xFE00);

    assert_eq!(ppu.oam, expected);
}

#[test]
fn oam_corruption_write_last_eligible_row() {
    let mut ppu = corruption_ppu(79);
    let mut expected = corruption_pattern();
    expected[152..160].copy_from_slice(&[0x63, 0xB4, 0xB5, 0xFE, 0x47, 0x90, 0xD9, 0x22]);

    ppu.oam_write_corruption(0xFE00);

    assert_eq!(ppu.oam, expected);
}

#[test]
fn oam_corruption_protects_first_row_and_other_modes() {
    for dot in [0, 3, 80, 251, 252, 455] {
        let mut ppu = corruption_ppu(dot);
        ppu.oam_write_corruption(0xFE00);
        ppu.oam_read_corruption(0xFE00);
        ppu.oam_read_idu_corruption(0xFE00);
        assert_eq!(ppu.oam, corruption_pattern(), "dot {dot}");
    }

    let mut ppu = corruption_ppu(16);
    ppu.tick(456 * 72 - 16);
    ppu.tick(456 * 72); // Enter VBlank.
    ppu.oam_write_corruption(0xFE00);
    ppu.oam_read_corruption(0xFE00);
    ppu.oam_read_idu_corruption(0xFE00);
    assert_eq!(ppu.oam, corruption_pattern());
}

#[test]
fn oam_corruption_ignores_addresses_outside_range() {
    for addr in [0x0000, 0xFDFF, 0xFF00, 0xFFFF] {
        let mut ppu = corruption_ppu(16);
        ppu.oam_write_corruption(addr);
        ppu.oam_read_corruption(addr);
        ppu.oam_read_idu_corruption(addr);
        assert_eq!(ppu.oam, corruption_pattern(), "address {addr:04X}");
    }
}

#[test]
fn oam_corruption_disabled_lcd() {
    let mut ppu = corruption_ppu(16);
    ppu.set_lcdc(0);
    ppu.oam_write_corruption(0xFE00);
    ppu.oam_read_corruption(0xFE00);
    ppu.oam_read_idu_corruption(0xFE00);
    assert_eq!(ppu.oam, corruption_pattern());
}
