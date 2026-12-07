mod apu_tests {
    use crate::bus::apu::AudioProccesingUnit;

    use super::*;

    // Helpers

    fn powered_apu() -> AudioProccesingUnit {
        let mut apu = AudioProccesingUnit::default();
        apu.write_byte(0xFF26, 0x80).unwrap();
        apu
    }

    // Initialization

    #[test]
    fn test_default_state() {
        let apu = AudioProccesingUnit::default();

        assert_eq!(apu.registers, [0; 0x16]);
        assert_eq!(apu.wave_ram, [0; 0x10]);
        assert!(!apu.enabled);
        assert_eq!(apu.channel_enable, [false; 4]);
        assert_eq!(apu.frame_step, 0);
    }

    #[test]
    fn test_default_register_values() {
        let apu = AudioProccesingUnit::default();

        let expected = [
            0x80, 0x3F, 0x00, 0xFF, 0xBF, 0xFF, 0x3F, 0x00, 0xFF, 0xBF, 0x7F, 0xFF, 0x9F, 0xFF,
            0xBF, 0xFF, 0xFF, 0x00, 0x00, 0xBF, 0x00, 0x00,
        ];

        for (index, value) in expected.into_iter().enumerate() {
            assert_eq!(apu.read_byte(0xFF10 + index as u16), Some(value));
        }

        assert_eq!(apu.read_byte(0xFF26), Some(0x70));
    }

    // Register masks

    #[test]
    fn test_read_masks() {
        let mut apu = powered_apu();

        let expected_masks = [
            0x80, 0x3F, 0x00, 0xFF, 0xBF, 0xFF, 0x3F, 0x00, 0xFF, 0xBF, 0x7F, 0xFF, 0x9F, 0xFF,
            0xBF, 0xFF, 0xFF, 0x00, 0x00, 0xBF, 0x00, 0x00,
        ];

        for (index, mask) in expected_masks.into_iter().enumerate() {
            for byte in 0u8..=255 {
                apu.registers[index] = byte;

                assert_eq!(
                    apu.read_byte(0xFF10 + index as u16),
                    Some(byte | mask),
                    "Register index {index:#04X}, byte {byte:#04X}"
                );
            }
        }
    }

    #[test]
    fn test_write_masks() {
        let mut apu = powered_apu();

        let expected_masks = [
            0x7F, 0xFF, 0xFF, 0xFF, 0xC7, 0x00, 0xFF, 0xFF, 0xFF, 0xC7, 0x80, 0xFF, 0x60, 0xFF,
            0xC7, 0x00, 0x3F, 0xFF, 0xFF, 0xC0, 0xFF, 0xFF,
        ];

        for (index, mask) in expected_masks.into_iter().enumerate() {
            for byte in 0u8..=255 {
                let addr = 0xFF10 + index as u16;

                assert_eq!(apu.write_byte(addr, byte), Some(()));

                assert_eq!(
                    apu.registers[index],
                    byte & mask,
                    "Address {addr:#06X}, byte {byte:#04X}"
                );
            }
        }
    }

    #[test]
    fn test_read_does_not_modify_registers() {
        let mut apu = powered_apu();

        for addr in 0xFF10..=0xFF25 {
            apu.write_byte(addr, 0xA5);
        }

        let original = apu.registers;

        for addr in 0xFF10..=0xFF25 {
            apu.read_byte(addr);
        }

        assert_eq!(apu.registers, original);
    }

    #[test]
    fn test_register_independence() {
        let mut apu = powered_apu();

        apu.write_byte(0xFF12, 0xAB);
        apu.write_byte(0xFF17, 0xCD);
        apu.write_byte(0xFF21, 0xEF);

        assert_eq!(apu.read_byte(0xFF12), Some(0xAB));
        assert_eq!(apu.read_byte(0xFF17), Some(0xCD));
        assert_eq!(apu.read_byte(0xFF21), Some(0xEF));

        apu.write_byte(0xFF17, 0x42);

        assert_eq!(apu.read_byte(0xFF12), Some(0xAB));
        assert_eq!(apu.read_byte(0xFF17), Some(0x42));
        assert_eq!(apu.read_byte(0xFF21), Some(0xEF));
    }

    // Power control

    #[test]
    fn test_power_on() {
        let mut apu = AudioProccesingUnit::default();

        apu.frame_step = 7;

        assert_eq!(apu.write_byte(0xFF26, 0x80), Some(()));

        assert!(apu.enabled);
        assert_eq!(apu.frame_step, 0);
        assert_eq!(apu.read_byte(0xFF26), Some(0xF0));
    }

    #[test]
    fn test_power_off() {
        let mut apu = powered_apu();

        apu.write_byte(0xFF26, 0x00);

        assert!(!apu.enabled);
        assert_eq!(apu.read_byte(0xFF26), Some(0x70));
    }

    #[test]
    fn test_power_off_clears_registers() {
        let mut apu = powered_apu();

        for addr in 0xFF10..=0xFF25 {
            apu.write_byte(addr, 0xFF);
        }

        apu.write_byte(0xFF26, 0x00);

        assert_eq!(apu.registers, [0; 0x16]);
    }

    #[test]
    fn test_power_off_disables_channels() {
        let mut apu = powered_apu();

        apu.channel_enable = [true; 4];

        assert_eq!(apu.read_byte(0xFF26), Some(0xFF));

        apu.write_byte(0xFF26, 0x00);

        assert_eq!(apu.channel_enable, [false; 4]);
        assert_eq!(apu.read_byte(0xFF26), Some(0x70));
    }

    #[test]
    fn test_power_off_resets_frame_step() {
        let mut apu = powered_apu();

        apu.frame_step = 5;

        apu.write_byte(0xFF26, 0x00);

        assert_eq!(apu.frame_step, 0);
    }

    #[test]
    fn test_repeated_power_on_preserves_state() {
        let mut apu = powered_apu();

        apu.write_byte(0xFF12, 0xAB);
        apu.write_byte(0xFF24, 0x77);
        apu.write_byte(0xFF25, 0xFF);

        apu.frame_step = 4;
        apu.channel_enable = [true, false, true, false];

        let original = apu.registers;

        apu.write_byte(0xFF26, 0xFF);

        assert!(apu.enabled);
        assert_eq!(apu.registers, original);
        assert_eq!(apu.frame_step, 4);

        assert_eq!(apu.channel_enable, [true, false, true, false]);
    }

    #[test]
    fn test_repeated_power_off_preserves_off_state_writes() {
        let mut apu = AudioProccesingUnit::default();

        apu.write_byte(0xFF11, 0x15);
        apu.write_byte(0xFF16, 0x25);
        apu.write_byte(0xFF1B, 0xA5);
        apu.write_byte(0xFF20, 0x35);

        let original = apu.registers;

        apu.write_byte(0xFF26, 0x00);

        assert!(!apu.enabled);
        assert_eq!(apu.registers, original);
    }

    // NR52

    #[test]
    fn test_nr52_channel_status_bits() {
        let mut apu = powered_apu();

        for status in 0u8..=15 {
            for channel in 0..4 {
                apu.channel_enable[channel] = status & (1 << channel) != 0;
            }

            assert_eq!(apu.read_byte(0xFF26), Some(0xF0 | status));
        }
    }

    #[test]
    fn test_nr52_channel_status_is_read_only() {
        let mut apu = powered_apu();

        apu.channel_enable = [true, false, true, false];

        for byte in 0x80u8..=0xFF {
            apu.write_byte(0xFF26, byte);

            assert_eq!(apu.channel_enable, [true, false, true, false]);

            assert_eq!(apu.read_byte(0xFF26), Some(0xF5));
        }
    }

    #[test]
    fn test_nr52_unused_bits() {
        let mut apu = AudioProccesingUnit::default();

        for byte in 0u8..=255 {
            apu.write_byte(0xFF26, byte);

            let expected = if byte & 0x80 != 0 { 0xF0 } else { 0x70 };

            assert_eq!(apu.read_byte(0xFF26), Some(expected));
        }
    }

    // Powered-off register writes

    #[test]
    fn test_powered_off_register_write_restrictions() {
        let mut apu = AudioProccesingUnit::default();

        for addr in 0xFF10..=0xFF25 {
            for byte in 0u8..=255 {
                let index = (addr - 0xFF10) as usize;

                let expected = match addr {
                    0xFF11 | 0xFF16 | 0xFF20 => byte & 0x3F,
                    0xFF1B => byte,
                    _ => 0x00,
                };

                assert_eq!(apu.write_byte(addr, byte), Some(()));

                assert_eq!(
                    apu.registers[index], expected,
                    "Address {addr:#06X}, byte {byte:#04X}"
                );
            }
        }
    }

    #[test]
    fn test_powered_off_length_writes_survive_power_on() {
        let mut apu = AudioProccesingUnit::default();

        apu.write_byte(0xFF11, 0xD5);
        apu.write_byte(0xFF16, 0xE5);
        apu.write_byte(0xFF1B, 0xAB);
        apu.write_byte(0xFF20, 0xF5);

        apu.write_byte(0xFF26, 0x80);

        assert_eq!(apu.registers[0x01], 0x15);
        assert_eq!(apu.registers[0x06], 0x25);
        assert_eq!(apu.registers[0x0B], 0xAB);
        assert_eq!(apu.registers[0x10], 0x35);
    }

    // Wave RAM

    #[test]
    fn test_wave_ram_default() {
        let apu = AudioProccesingUnit::default();

        for addr in 0xFF30..=0xFF3F {
            assert_eq!(apu.read_byte(addr), Some(0x00));
        }
    }

    #[test]
    fn test_wave_ram_read_write_powered_off() {
        let mut apu = AudioProccesingUnit::default();

        for addr in 0xFF30..=0xFF3F {
            for byte in 0u8..=255 {
                assert_eq!(apu.write_byte(addr, byte), Some(()));

                assert_eq!(apu.read_byte(addr), Some(byte));
            }
        }
    }

    #[test]
    fn test_wave_ram_read_write_powered_on() {
        let mut apu = powered_apu();

        for addr in 0xFF30..=0xFF3F {
            for byte in 0u8..=255 {
                assert_eq!(apu.write_byte(addr, byte), Some(()));

                assert_eq!(apu.read_byte(addr), Some(byte));
            }
        }
    }

    #[test]
    fn test_wave_ram_address_independence() {
        let mut apu = powered_apu();

        for index in 0u8..16 {
            apu.write_byte(0xFF30 + index as u16, index * 0x11);
        }

        for index in 0u8..16 {
            assert_eq!(apu.read_byte(0xFF30 + index as u16), Some(index * 0x11));
        }
    }

    #[test]
    fn test_wave_ram_preserved_across_power_cycles() {
        let mut apu = powered_apu();

        for index in 0u8..16 {
            apu.write_byte(0xFF30 + index as u16, 0xA0 + index);
        }

        let original = apu.wave_ram;

        for _ in 0..10 {
            apu.write_byte(0xFF26, 0x00);

            assert_eq!(apu.wave_ram, original);

            apu.write_byte(0xFF26, 0x80);

            assert_eq!(apu.wave_ram, original);
        }
    }

    // Address mapping

    #[test]
    fn test_unused_registers() {
        let mut apu = powered_apu();

        for addr in [0xFF15, 0xFF1F] {
            for byte in 0u8..=255 {
                assert_eq!(apu.write_byte(addr, byte), Some(()));

                assert_eq!(apu.read_byte(addr), Some(0xFF));
            }
        }

        let original = apu.registers;
        let original_wave = apu.wave_ram;

        for addr in 0xFF27..=0xFF2F {
            for byte in 0u8..=255 {
                assert_eq!(apu.write_byte(addr, byte), Some(()));

                assert_eq!(apu.read_byte(addr), Some(0xFF));
            }
        }

        assert_eq!(apu.registers, original);
        assert_eq!(apu.wave_ram, original_wave);
    }

    #[test]
    fn test_unmapped_addresses() {
        let mut apu = powered_apu();

        for addr in [0x0000, 0x8000, 0xFF00, 0xFF0F, 0xFF40, 0xFF50, 0xFFFF] {
            assert_eq!(apu.read_byte(addr), None);
            assert_eq!(apu.write_byte(addr, 0xFF), None);
        }
    }
}

mod apu_audio_tests {
    use crate::bus::apu::{AudioProccesingUnit, BUFFER_LIMIT};

    use super::*;

    fn powered() -> AudioProccesingUnit {
        let mut apu = AudioProccesingUnit::default();
        apu.write_byte(0xFF26, 0x80);
        apu
    }

    #[test]
    fn div_reset_clocks_only_on_falling_edge() {
        let mut apu = powered();
        apu.div_transition(0x0FFF, 0);
        assert_eq!(apu.frame_step, 0);
        apu.div_transition(0x1000, 0);
        assert_eq!(apu.frame_step, 1);
        apu.div_transition(0, 0);
        assert_eq!(apu.frame_step, 1);
    }

    #[test]
    fn div_edges_ignored_while_powered_off() {
        let mut apu = powered();
        apu.div_transition(0x1FFF, 0x2000);
        apu.write_byte(0xFF26, 0);
        apu.div_transition(0x1000, 0);
        assert_eq!(apu.frame_step, 0);
        apu.write_byte(0xFF26, 0x80);
        apu.tick(16384);
        assert_eq!(apu.frame_step, 0);
        apu.div_transition(0x1FFF, 0x2000);
        assert_eq!(apu.frame_step, 1);
    }

    #[test]
    fn frame_timing_and_wrap() {
        let mut apu = powered();
        apu.tick(8191);
        apu.div_transition(0x0000, 0x1000);
        apu.div_transition(0x1FFE, 0x1FFF);
        assert_eq!(apu.frame_step, 0);
        apu.tick(1);
        apu.div_transition(0x1FFF, 0x2000);
        assert_eq!(apu.frame_step, 1);
        for _ in 0..7 {
            apu.tick(8192);
            apu.div_transition(0x1FFF, 0x2000);
        }
        assert_eq!(apu.frame_step, 0);
    }

    #[test]
    fn frame_phase_reset() {
        let mut apu = powered();
        apu.tick(8000);
        apu.write_byte(0xFF26, 0);
        apu.tick(9000);
        apu.write_byte(0xFF26, 0x80);
        apu.tick(192);
        assert_eq!(apu.frame_step, 0);
    }

    #[test]
    fn all_channel_triggers_require_dac() {
        let mut apu = powered();
        for (dac, trigger, value, bit) in [
            (0xFF12, 0xFF14, 0xF0, 1),
            (0xFF17, 0xFF19, 0xF0, 2),
            (0xFF1A, 0xFF1E, 0x80, 4),
            (0xFF21, 0xFF23, 0xF0, 8),
        ] {
            apu.write_byte(trigger, 0x80);
            assert_eq!(apu.read_byte(0xFF26).unwrap() & bit, 0);
            apu.write_byte(dac, value);
            apu.write_byte(trigger, 0x80);
            assert_ne!(apu.read_byte(0xFF26).unwrap() & bit, 0);
            apu.write_byte(dac, 0);
            assert_eq!(apu.read_byte(0xFF26).unwrap() & bit, 0);
        }
    }

    #[test]
    fn length_expiration_all_channels() {
        let mut apu = powered();
        for (length, dac, trigger, value, initial) in [
            (0xFF11, 0xFF12, 0xFF14, 0xF0, 63),
            (0xFF16, 0xFF17, 0xFF19, 0xF0, 63),
            (0xFF1B, 0xFF1A, 0xFF1E, 0x80, 255),
            (0xFF20, 0xFF21, 0xFF23, 0xF0, 63),
        ] {
            apu.write_byte(length, initial);
            apu.write_byte(dac, value);
            apu.write_byte(trigger, 0xC0);
        }
        assert_eq!(apu.read_byte(0xFF26), Some(0xFF));
        apu.div_transition(0x1FFF, 0x2000);
        assert_eq!(apu.read_byte(0xFF26), Some(0xF0));
    }

    #[test]
    fn dmg_length_preserved_on_power_off() {
        let mut apu = powered();
        apu.write_byte(0xFF11, 60);
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF14, 0xC0);
        apu.div_transition(0x1FFF, 0x2000);
        apu.write_byte(0xFF26, 0);
        assert_eq!(apu.channels[0].length, 3);
        apu.write_byte(0xFF26, 0x80);
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF14, 0xC0);
        assert_eq!(apu.channels[0].length, 3);
    }

    #[test]
    fn length_extra_clock() {
        let mut apu = powered();
        apu.div_transition(0x1FFF, 0x2000);
        apu.write_byte(0xFF11, 63);
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF14, 0xC0);
        assert_eq!(apu.channels[0].length, 63);
        assert!(apu.channel_enable[0]);
    }

    #[test]
    fn pulse_period_and_duty() {
        let mut apu = powered();
        apu.write_byte(0xFF16, 0x80);
        apu.write_byte(0xFF17, 0xF0);
        apu.write_byte(0xFF18, 0xFF);
        apu.write_byte(0xFF19, 0x87);
        assert_eq!(apu.period(1), 4);
        apu.tick(3);
        assert_eq!(apu.channels[1].position, 0);
        apu.tick(1);
        assert_eq!(apu.channels[1].position, 1);
        assert_eq!(apu.digital_sample(1), 0);
        apu.tick(16);
        assert_eq!(apu.channels[1].position, 5);
        assert_eq!(apu.digital_sample(1), 15);
    }

    #[test]
    fn envelope_decrease_and_increase() {
        let mut apu = powered();
        apu.write_byte(0xFF12, 0x21);
        apu.write_byte(0xFF14, 0x80);
        apu.write_byte(0xFF17, 0xD9);
        apu.write_byte(0xFF19, 0x80);
        for _ in 0..3 {
            apu.clock_envelope();
        }
        assert_eq!(apu.channels[0].volume, 0);
        assert_eq!(apu.channels[1].volume, 15);
        assert!(apu.channel_enable[0]);
    }

    #[test]
    fn envelope_pace_zero() {
        let mut apu = powered();
        apu.write_byte(0xFF21, 0xA0);
        apu.write_byte(0xFF23, 0x80);
        for _ in 0..32 {
            apu.clock_envelope();
        }
        assert_eq!(apu.channels[3].volume, 10);
    }

    #[test]
    fn sweep_overflow_on_trigger() {
        let mut apu = powered();
        apu.write_byte(0xFF10, 0x11);
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF13, 0xFF);
        apu.write_byte(0xFF14, 0x87);
        assert!(!apu.channel_enable[0]);
    }

    #[test]
    fn sweep_updates_frequency_and_checks_again() {
        let mut apu = powered();
        apu.write_byte(0xFF10, 0x11);
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF13, 0xE8);
        apu.write_byte(0xFF14, 0x83);
        assert!(apu.channel_enable[0]);
        apu.clock_sweep();
        assert_eq!(apu.frequency(0), 1500);
        assert!(!apu.channel_enable[0]);
    }

    #[test]
    fn wave_nibbles_and_volume() {
        let mut apu = powered();

        apu.write_byte(0xFF30, 0xA6);
        apu.write_byte(0xFF1A, 0x80);
        apu.write_byte(0xFF1C, 0x20);
        apu.write_byte(0xFF1D, 0xFF);
        apu.write_byte(0xFF1E, 0x87);

        assert_eq!(apu.digital_sample(2), 10);

        // Initial trigger delay.
        apu.tick(7);
        assert_eq!(apu.digital_sample(2), 10);

        apu.tick(1);
        assert_eq!(apu.digital_sample(2), 6);

        apu.write_byte(0xFF1C, 0x40);
        assert_eq!(apu.digital_sample(2), 3);

        apu.write_byte(0xFF1C, 0x60);
        assert_eq!(apu.digital_sample(2), 1);
    }

    #[test]
    fn noise_lfsr_and_width() {
        let mut apu = powered();
        apu.write_byte(0xFF21, 0xF0);
        apu.write_byte(0xFF22, 0x08);
        apu.write_byte(0xFF23, 0x80);
        assert_eq!(apu.lfsr, 0x7FFF);
        apu.tick(8);
        assert_eq!(apu.lfsr, 0x3FBF);
    }

    #[test]
    fn stereo_routing_and_master_volume() {
        let mut apu = powered();
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF24, 0x70);
        apu.write_byte(0xFF25, 0x10);
        let sample = apu.mix();
        assert_eq!(sample, [0.25, 0.0]);
        apu.capacitor = [0.0; 2];
        apu.write_byte(0xFF25, 1);
        assert_eq!(apu.mix(), [0.0, 1.0 / 32.0]);
    }

    #[test]
    fn sample_rate_and_buffer_drain() {
        let mut apu = AudioProccesingUnit::default();
        for _ in 0..64 {
            apu.tick(65535);
        }
        apu.tick(64);
        // Buffer is bounded even when nobody consumes samples.
        assert_eq!(apu.take_samples().len(), BUFFER_LIMIT);
        assert!(apu.take_samples().is_empty());
        let mut count = 0;
        for _ in 0..64 {
            apu.tick(65535);
            count += apu.take_samples().len();
        }
        apu.tick(64);
        count += apu.take_samples().len();
        assert_eq!(count, 96_000);
    }

    #[test]
    fn tick_partition_invariance() {
        let mut a = powered();
        let mut b = powered();
        for apu in [&mut a, &mut b] {
            for (addr, value) in [
                (0xFF16, 0x80),
                (0xFF17, 0xF1),
                (0xFF18, 0xE0),
                (0xFF19, 0x87),
                (0xFF24, 0x77),
                (0xFF25, 0x22),
            ] {
                apu.write_byte(addr, value);
            }
        }
        a.tick(16000);
        for _ in 0..1000 {
            b.tick(16);
        }
        assert_eq!(a.take_samples(), b.take_samples());
        assert_eq!(a.frame_step, b.frame_step);
        assert_eq!(a.channels[1].position, b.channels[1].position);
    }
    #[test]
    fn sweep_zero_shift_does_not_calculate_on_trigger() {
        let mut apu = powered();

        apu.write_byte(0xFF10, 0x10);
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF13, 0xFF);
        apu.write_byte(0xFF14, 0x87);

        assert!(apu.channel_enable[0]);
        assert!(apu.sweep_enabled);
        assert_eq!(apu.sweep_shadow, 2047);
    }

    #[test]
    fn sweep_zero_shift_checks_periodic_overflow() {
        let mut apu = powered();

        apu.write_byte(0xFF10, 0x10);
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF13, 0xFF);
        apu.write_byte(0xFF14, 0x87);

        assert!(apu.channel_enable[0]);

        apu.clock_sweep();

        assert!(!apu.channel_enable[0]);
        assert_eq!(apu.sweep_shadow, 2047);
    }

    #[test]
    fn sweep_zero_shift_negate_clear_disables_channel() {
        let mut apu = powered();

        apu.write_byte(0xFF10, 0x18);
        apu.write_byte(0xFF12, 0xF0);
        apu.write_byte(0xFF13, 0x00);
        apu.write_byte(0xFF14, 0x84);

        assert!(apu.channel_enable[0]);
        assert!(!apu.sweep_negated);

        apu.clock_sweep();

        assert!(apu.sweep_negated);
        assert!(apu.channel_enable[0]);
        assert_eq!(apu.sweep_shadow, 1024);
        assert_eq!(apu.frequency(0), 1024);

        apu.write_byte(0xFF10, 0x10);

        assert!(!apu.channel_enable[0]);
    }

    #[test]
    fn wave_ram_read_access_window() {
        let mut apu = powered();

        apu.write_byte(0xFF30, 0xA6);
        apu.write_byte(0xFF31, 0xB7);

        apu.write_byte(0xFF1A, 0x80);
        apu.write_byte(0xFF1D, 0xFC);
        apu.write_byte(0xFF1E, 0x87);

        // Access blocked immediately after trigger.
        assert_eq!(apu.read_byte(0xFF30), Some(0xFF));

        apu.tick(13);
        assert_eq!(apu.read_byte(0xFF30), Some(0xFF));

        // First sample fetch: period 8 + trigger delay 6.
        apu.tick(1);
        assert_eq!(apu.wave_access_cycles, 2);

        // Address is redirected to the current wave byte.
        assert_eq!(apu.read_byte(0xFF3F), Some(0xA6));

        apu.tick(1);
        assert_eq!(apu.read_byte(0xFF31), Some(0xA6));

        apu.tick(1);
        assert_eq!(apu.read_byte(0xFF30), Some(0xFF));

        // Disabling CH3 restores normal access.
        apu.write_byte(0xFF1A, 0x00);

        assert_eq!(apu.read_byte(0xFF30), Some(0xA6));
        assert_eq!(apu.read_byte(0xFF31), Some(0xB7));
    }

    #[test]
    fn wave_ram_write_access_window() {
        let mut apu = powered();

        apu.write_byte(0xFF30, 0xA6);
        apu.write_byte(0xFF31, 0xB7);

        apu.write_byte(0xFF1A, 0x80);
        apu.write_byte(0xFF1D, 0xFC);
        apu.write_byte(0xFF1E, 0x87);

        // Blocked write.
        apu.write_byte(0xFF30, 0xFF);
        assert_eq!(apu.wave_ram[0], 0xA6);

        apu.tick(14);

        // Redirected write.
        apu.write_byte(0xFF31, 0x42);
        assert_eq!(apu.wave_ram[0], 0x42);
        assert_eq!(apu.wave_ram[1], 0xB7);

        apu.tick(2);

        // Access window closed.
        apu.write_byte(0xFF30, 0x99);
        assert_eq!(apu.wave_ram[0], 0x42);

        apu.write_byte(0xFF1A, 0x00);
        apu.write_byte(0xFF31, 0x99);

        assert_eq!(apu.wave_ram[1], 0x99);
    }

    #[test]
    fn wave_retrigger_corrupts_single_byte() {
        let mut apu = powered();

        for i in 0..16 {
            apu.write_byte(0xFF30 + i, (i * 17) as u8);
        }

        apu.write_byte(0xFF1A, 0x80);
        apu.write_byte(0xFF1D, 0xFC);
        apu.write_byte(0xFF1E, 0x87);

        // Next sample belongs to wave byte 3.
        apu.channels[2].position = 5;
        apu.channels[2].timer = 2;

        apu.write_byte(0xFF1E, 0x87);

        assert_eq!(&apu.wave_ram[..4], &[0x33, 0x11, 0x22, 0x33]);

        assert_eq!(apu.channels[2].position, 0);
        assert_eq!(apu.channels[2].timer, 14);
        assert_eq!(apu.wave_access_cycles, 0);
    }

    #[test]
    fn wave_retrigger_corrupts_aligned_block() {
        let mut apu = powered();

        for i in 0..16 {
            apu.write_byte(0xFF30 + i, (i * 17) as u8);
        }

        apu.write_byte(0xFF1A, 0x80);
        apu.write_byte(0xFF1D, 0xFC);
        apu.write_byte(0xFF1E, 0x87);

        // Next sample belongs to wave byte 9.
        apu.channels[2].position = 17;
        apu.channels[2].timer = 2;

        let original = apu.wave_ram;

        apu.write_byte(0xFF1E, 0x87);

        assert_eq!(&apu.wave_ram[..4], &[0x88, 0x99, 0xAA, 0xBB]);

        assert_eq!(&apu.wave_ram[4..], &original[4..]);
    }

    #[test]
    fn wave_retrigger_outside_corruption_window() {
        for timer in [1, 3, 4, 8] {
            let mut apu = powered();

            for i in 0..16 {
                apu.write_byte(0xFF30 + i, (i * 17) as u8);
            }

            apu.write_byte(0xFF1A, 0x80);
            apu.write_byte(0xFF1D, 0xFC);
            apu.write_byte(0xFF1E, 0x87);

            apu.channels[2].position = 17;
            apu.channels[2].timer = timer;

            let original = apu.wave_ram;

            apu.write_byte(0xFF1E, 0x87);

            assert_eq!(apu.wave_ram, original);
        }
    }
}
