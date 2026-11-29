use super::PixelProcessingUnit;
use super::{SCREEN_HEIGHT, SCREEN_WIDTH};

fn enabled_ppu() -> PixelProcessingUnit {
    let mut ppu = PixelProcessingUnit::default();
    ppu.lcdc = 0x80;
    ppu
}

#[test]
fn test_ppu_stays_idle_when_lcd_is_disabled() {
    let mut ppu = PixelProcessingUnit::default();

    ppu.tick(1000);

    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.ly, 0);
    assert_eq!(ppu.stat, 0x04);

    ppu.lcdc = 0x80;
    ppu.tick(500);

    assert_eq!(ppu.t, 44);
    assert_eq!(ppu.ly, 1);

    let stat = ppu.stat;

    ppu.lcdc = 0x00;
    ppu.tick(1000);

    assert_eq!(ppu.t, 44);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat, stat);
}

#[test]
fn test_ppu_visible_scanline_mode_boundaries() {
    let mut ppu = enabled_ppu();

    ppu.tick(0);
    assert_eq!(ppu.stat & 0x03, 2);

    // OAM Scan: dots 0-79.
    ppu.tick(79);
    assert_eq!(ppu.t, 79);
    assert_eq!(ppu.stat & 0x03, 2);

    // Pixel Transfer begins at dot 80.
    ppu.tick(1);
    assert_eq!(ppu.t, 80);
    assert_eq!(ppu.stat & 0x03, 3);

    ppu.tick(171);
    assert_eq!(ppu.t, 251);
    assert_eq!(ppu.stat & 0x03, 3);

    // HBlank begins at dot 252.
    ppu.tick(1);
    assert_eq!(ppu.t, 252);
    assert_eq!(ppu.stat & 0x03, 0);

    ppu.tick(203);
    assert_eq!(ppu.t, 455);
    assert_eq!(ppu.stat & 0x03, 0);

    // The next scanline begins at dot 456.
    ppu.tick(1);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat & 0x03, 2);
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
    assert_eq!(ppu.stat & 0x03, 2);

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
    assert_eq!(ppu.stat & 0x04, 0x04);

    ppu.tick(456);

    assert_eq!(ppu.ly, 3);
    assert_eq!(ppu.stat & 0x04, 0);
}

#[test]
fn test_ppu_preserves_stat_interrupt_enable_bits() {
    let mut ppu = enabled_ppu();

    // Enable all STAT interrupt sources.
    ppu.stat |= 0x78;

    ppu.tick(80);

    assert_eq!(ppu.stat & 0x78, 0x78);
    assert_eq!(ppu.stat & 0x03, 3);
    assert_eq!(ppu.stat & 0x04, 0x04);

    ppu.tick(172);

    assert_eq!(ppu.stat & 0x78, 0x78);
    assert_eq!(ppu.stat & 0x03, 0);

    ppu.tick(204);

    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat & 0x78, 0x78);
    assert_eq!(ppu.stat & 0x03, 2);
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

    // Entering HBlank must trigger one STAT interrupt.
    assert_eq!(ppu.tick(1), 0x02);
    assert_eq!(ppu.t, 252);
    assert_eq!(ppu.stat & 0x03, 0);

    // Remaining in HBlank must not retrigger the interrupt.
    assert_eq!(ppu.tick(100), 0x00);
    assert_eq!(ppu.tick(0), 0x00);

    // Advance to the next scanline.
    assert_eq!(ppu.tick(104), 0x00);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.stat & 0x03, 2);

    // Entering HBlank again must trigger another interrupt.
    assert_eq!(ppu.tick(252), 0x02);
    assert_eq!(ppu.stat & 0x03, 0);
}

#[test]
fn test_stat_irq_triggers_on_oam_scan_entry() {
    let mut ppu = enabled_ppu();

    // Enable the mode 2 (OAM Scan) interrupt.
    ppu.stat |= 0x20;

    // The PPU starts in mode 2.
    assert_eq!(ppu.tick(0), 0x02);
    assert_eq!(ppu.stat & 0x03, 2);

    // Staying in mode 2 must not retrigger.
    assert_eq!(ppu.tick(40), 0x00);

    // Leave mode 2.
    assert_eq!(ppu.tick(40), 0x00);
    assert_eq!(ppu.stat & 0x03, 3);

    // The next scanline begins in mode 2.
    assert_eq!(ppu.tick(376), 0x02);
    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 2);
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
    assert_eq!(ppu.tick(456), 0x02);
    assert_eq!(ppu.ly, 2);
    assert_eq!(ppu.stat & 0x04, 0x04);

    // Coincidence remains active throughout the scanline.
    assert_eq!(ppu.tick(80), 0x00);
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
    assert_eq!(ppu.tick(172), 0x00);
    assert_eq!(ppu.stat & 0x03, 0);

    // At the next scanline, LY no longer matches LYC.
    assert_eq!(ppu.tick(204), 0x00);
    assert_eq!(ppu.ly, 1);

    // The shared signal can rise again on the next HBlank.
    assert_eq!(ppu.tick(252), 0x02);
}

#[test]
fn test_stat_irq_detects_intermediate_mode_transitions() {
    let mut ppu = enabled_ppu();

    // Enable only the HBlank interrupt.
    ppu.stat |= 0x08;

    // A single call crosses modes 2, 3, 0, and returns to 2.
    assert_eq!(ppu.tick(456), 0x02);

    assert_eq!(ppu.ly, 1);
    assert_eq!(ppu.t, 0);
    assert_eq!(ppu.stat & 0x03, 2);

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

    // Enable the mode 2 STAT interrupt while LCD is disabled.
    ppu.stat |= 0x20;

    assert_eq!(ppu.tick(1000), 0x00);
    assert_eq!(ppu.ly, 0);
    assert_eq!(ppu.t, 0);

    // Enabling LCD allows the mode 2 condition to trigger.
    ppu.lcdc = 0x80;

    assert_eq!(ppu.tick(0), 0x02);
    assert_eq!(ppu.tick(20), 0x00);

    // Disabling LCD prevents further requests.
    ppu.lcdc = 0x00;

    assert_eq!(ppu.tick(1000), 0x00);
    assert_eq!(ppu.t, 20);

    // The interrupt line can rise again after enabling LCD.
    ppu.lcdc = 0x80;

    assert_eq!(ppu.tick(0), 0x02);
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

    // LCDC bit 4 = 1: unsigned addressing.
    ppu.lcdc = 0x10;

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

    // LCDC bit 4 = 0: signed addressing.
    ppu.lcdc = 0x00;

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
    ppu.lcdc = 0x10;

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
    ppu.lcdc = 0x00;

    // Tile 5 now starts at 0x9050.
    ppu.vram[0x1050] = 0x00;
    ppu.vram[0x1051] = 0xFF;

    assert_eq!(ppu.get_tile_row(5, 0), [u2::new(2); 8]);

    // Switch back to unsigned addressing.
    ppu.lcdc = 0x10;

    assert_eq!(ppu.get_tile_row(5, 0), [u2::new(1); 8]);
}

#[test]
fn tile_row_last_tile() {
    let mut ppu = PixelProcessingUnit::default();

    // Unsigned addressing.
    ppu.lcdc = 0x10;

    // Tile 255, row 7: addresses 0x8FFE and 0x8FFF.
    ppu.vram[0x0FFE] = 0x55;
    ppu.vram[0x0FFF] = 0x33;

    assert_eq!(
        ppu.get_tile_row(0xFF, 7),
        color_row([0, 1, 2, 3, 0, 1, 2, 3])
    );

    // Signed addressing.
    ppu.lcdc = 0x00;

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
