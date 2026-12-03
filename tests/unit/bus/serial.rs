mod serial_tests {
    use crate::bus::serial::Serial;

    use super::*;

    fn start_transfer(serial: &mut Serial, byte: u8) {
        serial.write_byte(0xFF01, byte).unwrap();
        serial.write_byte(0xFF02, 0x81).unwrap();
    }

    // Initialization and registers

    #[test]
    fn test_default_state() {
        let serial = Serial::default();

        assert_eq!(serial.sb, 0);
        assert_eq!(serial.sc, 0);
        assert_eq!(serial.cycles, 0);
        assert_eq!(serial.bits, 0);
        assert_eq!(serial.outgoing, 0);
        assert!(serial.output.is_empty());
    }

    #[test]
    fn test_default_register_values() {
        let serial = Serial::default();

        assert_eq!(serial.read_byte(0xFF01), Some(0x00));
        assert_eq!(serial.read_byte(0xFF02), Some(0x7E));
    }

    #[test]
    fn test_sb_read_write() {
        let mut serial = Serial::default();

        for byte in 0u8..=255 {
            assert_eq!(serial.write_byte(0xFF01, byte), Some(()));

            assert_eq!(serial.read_byte(0xFF01), Some(byte));
        }
    }

    #[test]
    fn test_sc_write_mask() {
        let mut serial = Serial::default();

        for byte in 0u8..=255 {
            serial.write_byte(0xFF02, byte);

            assert_eq!(serial.sc, byte & 0x81);
        }
    }

    #[test]
    fn test_sc_read_mask() {
        let mut serial = Serial::default();

        for byte in 0u8..=255 {
            serial.write_byte(0xFF02, byte);

            assert_eq!(serial.read_byte(0xFF02), Some((byte & 0x81) | 0x7E));
        }
    }

    #[test]
    fn test_unmapped_addresses() {
        let mut serial = Serial::default();

        for addr in [0x0000, 0xFF00, 0xFF03, 0xFF04, 0xFFFF] {
            assert_eq!(serial.read_byte(addr), None);
            assert_eq!(serial.write_byte(addr, 0xFF), None);
        }
    }

    // Clock and transfer timing

    #[test]
    fn test_inactive_transfer() {
        let mut serial = Serial::default();

        serial.write_byte(0xFF01, 0x42);
        serial.write_byte(0xFF02, 0x01);

        assert_eq!(serial.tick(4096), 0);
        assert_eq!(serial.sb, 0x42);
        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 0);
        assert!(serial.output.is_empty());
    }

    #[test]
    fn test_external_clock() {
        let mut serial = Serial::default();

        serial.write_byte(0xFF01, 0x42);
        serial.write_byte(0xFF02, 0x80);

        assert_eq!(serial.tick(u16::MAX), 0);
        assert_eq!(serial.sb, 0x42);
        assert_eq!(serial.sc, 0x80);
        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 0);
        assert!(serial.output.is_empty());
    }

    #[test]
    fn test_zero_cycles() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        assert_eq!(serial.tick(0), 0);
        assert_eq!(serial.sb, 0x42);
        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 0);
    }

    #[test]
    fn test_less_than_one_bit() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        assert_eq!(serial.tick(511), 0);
        assert_eq!(serial.sb, 0x42);
        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 511);
    }

    #[test]
    fn test_exactly_one_bit() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x80);

        assert_eq!(serial.tick(512), 0);

        assert_eq!(serial.sb, 0x01);
        assert_eq!(serial.outgoing, 0x01);
        assert_eq!(serial.bits, 1);
        assert_eq!(serial.cycles, 0);
    }

    #[test]
    fn test_cycle_accumulation() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x80);

        assert_eq!(serial.tick(200), 0);
        assert_eq!(serial.tick(311), 0);

        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 511);

        assert_eq!(serial.tick(1), 0);

        assert_eq!(serial.bits, 1);
        assert_eq!(serial.cycles, 0);
    }

    #[test]
    fn test_remaining_cycles() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        assert_eq!(serial.tick(600), 0);

        assert_eq!(serial.bits, 1);
        assert_eq!(serial.cycles, 88);

        assert_eq!(serial.tick(424), 0);

        assert_eq!(serial.bits, 2);
        assert_eq!(serial.cycles, 0);
    }

    #[test]
    fn test_multiple_bits_per_tick() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0xA5);

        assert_eq!(serial.tick(2048), 0);

        assert_eq!(serial.bits, 4);
        assert_eq!(serial.sb, 0x5F);
        assert_eq!(serial.outgoing, 0x0A);
        assert_eq!(serial.cycles, 0);
    }

    #[test]
    fn test_bit_order_msb_first() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0xA6);

        let expected = [0x01, 0x02, 0x05, 0x0A, 0x14, 0x29, 0x53];

        for (index, value) in expected.into_iter().enumerate() {
            assert_eq!(serial.tick(512), 0);
            assert_eq!(serial.outgoing, value);
            assert_eq!(serial.bits, (index + 1) as u8);
        }

        assert_eq!(serial.tick(512), 0x08);
        assert_eq!(serial.take_output(), vec![0xA6]);
    }

    #[test]
    fn test_disconnected_input_bits() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x00);

        let expected = [0x01, 0x03, 0x07, 0x0F, 0x1F, 0x3F, 0x7F, 0xFF];

        for (index, value) in expected.into_iter().enumerate() {
            let interrupt = serial.tick(512);

            assert_eq!(serial.sb, value);
            assert_eq!(interrupt, if index == 7 { 0x08 } else { 0 });
        }
    }

    // Transfer completion

    #[test]
    fn test_not_completed_at_4095_cycles() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        assert_eq!(serial.tick(4095), 0);

        assert_eq!(serial.bits, 7);
        assert_eq!(serial.cycles, 511);
        assert_eq!(serial.sc, 0x81);
        assert!(serial.output.is_empty());
    }

    #[test]
    fn test_completed_at_4096_cycles() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        assert_eq!(serial.tick(4096), 0x08);
        assert_eq!(serial.sb, 0xFF);
        assert_eq!(serial.output, vec![0x42]);
    }

    #[test]
    fn test_completion_clears_start_bit() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        assert_eq!(serial.read_byte(0xFF02), Some(0xFF));

        serial.tick(4096);

        assert_eq!(serial.sc, 0x01);
        assert_eq!(serial.read_byte(0xFF02), Some(0x7F));
    }

    #[test]
    fn test_completion_resets_counters() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        serial.tick(4096);

        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 0);
        assert_eq!(serial.outgoing, 0);
    }

    #[test]
    fn test_interrupt_generated_only_once() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        assert_eq!(serial.tick(4096), 0x08);

        for _ in 0..10 {
            assert_eq!(serial.tick(4096), 0);
        }

        assert_eq!(serial.output, vec![0x42]);
    }

    #[test]
    fn test_excess_cycles_are_discarded() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        assert_eq!(serial.tick(511), 0);
        assert_eq!(serial.tick(u16::MAX), 0x08);

        assert_eq!(serial.cycles, 0);
        assert_eq!(serial.bits, 0);
        assert_eq!(serial.output, vec![0x42]);

        start_transfer(&mut serial, 0x43);

        assert_eq!(serial.tick(511), 0);
        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 511);
    }

    // Cancellation and restart

    #[test]
    fn test_cancel_transfer() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        serial.tick(2048);

        let sb = serial.sb;

        serial.write_byte(0xFF02, 0x01);

        assert_eq!(serial.sc, 0x01);
        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 0);
        assert_eq!(serial.outgoing, 0);

        assert_eq!(serial.tick(4096), 0);
        assert_eq!(serial.sb, sb);
        assert!(serial.output.is_empty());
    }

    #[test]
    fn test_restart_active_transfer() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);

        serial.tick(1800);

        start_transfer(&mut serial, 0xA5);

        assert_eq!(serial.bits, 0);
        assert_eq!(serial.cycles, 0);
        assert_eq!(serial.outgoing, 0);

        assert_eq!(serial.tick(4095), 0);
        assert!(serial.output.is_empty());

        assert_eq!(serial.tick(1), 0x08);
        assert_eq!(serial.output, vec![0xA5]);
    }

    #[test]
    fn test_sb_write_preserves_transfer_state() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0xFF);

        serial.tick(600);

        serial.write_byte(0xFF01, 0x00);

        assert_eq!(serial.sb, 0x00);
        assert_eq!(serial.sc, 0x81);
        assert_eq!(serial.bits, 1);
        assert_eq!(serial.cycles, 88);
        assert_eq!(serial.outgoing, 1);
    }

    #[test]
    fn test_sb_write_during_transfer() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0xA5);

        // First four outgoing bits: 1010.
        assert_eq!(serial.tick(2048), 0);

        // Remaining four outgoing bits: 0011.
        serial.write_byte(0xFF01, 0x30);

        assert_eq!(serial.tick(2048), 0x08);

        assert_eq!(serial.output, vec![0xA3]);
        assert_eq!(serial.sb, 0x0F);
    }

    // Output buffer

    #[test]
    fn test_all_possible_bytes() {
        let mut serial = Serial::default();

        for byte in 0u8..=255 {
            start_transfer(&mut serial, byte);

            assert_eq!(serial.tick(4096), 0x08);
            assert_eq!(serial.sb, 0xFF);
        }

        let expected: Vec<u8> = (0u8..=255).collect();

        assert_eq!(serial.take_output(), expected);
    }

    #[test]
    fn test_multiple_transfers_output_order() {
        let mut serial = Serial::default();

        for &byte in b"rustedGB" {
            start_transfer(&mut serial, byte);

            assert_eq!(serial.tick(4096), 0x08);
        }

        assert_eq!(serial.take_output(), b"rustedGB".to_vec());
    }

    #[test]
    fn test_take_output_clears_buffer() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x42);
        serial.tick(4096);

        assert_eq!(serial.take_output(), vec![0x42]);
        assert!(serial.output.is_empty());
        assert!(serial.take_output().is_empty());
    }

    #[test]
    fn test_take_output_during_transfer() {
        let mut serial = Serial::default();

        start_transfer(&mut serial, 0x41);
        serial.tick(4096);

        start_transfer(&mut serial, 0x42);
        serial.tick(2048);

        assert_eq!(serial.take_output(), vec![0x41]);

        assert_eq!(serial.bits, 4);
        assert_eq!(serial.sc, 0x81);

        assert_eq!(serial.tick(2048), 0x08);

        assert_eq!(serial.take_output(), vec![0x42]);
    }
}

mod serial_integration_tests {
    use crate::{bus::Bus, cartridge::Cartridge, cpu::Cpu};
    use tempfile::tempdir;

    // Helpers

    fn make_cpu(program: &[u8]) -> Cpu {
        let dir = tempdir().unwrap();
        let path = dir.path().join("serial.gb");

        let mut rom = vec![0x00; 0x8000];

        rom[0x0147] = 0x00;
        rom[0x0148] = 0x00;
        rom[0x0149] = 0x00;

        assert!(program.len() <= 0x47);

        rom[0x0100..0x0100 + program.len()].copy_from_slice(program);

        std::fs::write(&path, rom).unwrap();

        let cartridge = Cartridge::load(path.to_str().unwrap()).unwrap();

        Cpu::frontend_load(cartridge)
    }

    fn run_steps(cpu: &mut Cpu, steps: usize) {
        for _ in 0..steps {
            cpu.frontend_step().unwrap();
        }
    }

    fn read_if(cpu: &Cpu) -> u8 {
        cpu.frontend_bus().read_byte(0xFF0F).unwrap()
    }

    fn read_sb(cpu: &Cpu) -> u8 {
        cpu.frontend_bus().read_byte(0xFF01).unwrap()
    }

    fn read_sc(cpu: &Cpu) -> u8 {
        cpu.frontend_bus().read_byte(0xFF02).unwrap()
    }

    fn run_until_serial_interrupt(cpu: &mut Cpu) {
        for _ in 0..2048 {
            if read_if(cpu) & 0x08 != 0 {
                return;
            }

            cpu.frontend_step().unwrap();
        }

        assert_ne!(read_if(cpu) & 0x08, 0, "Serial interrupt was not requested");
    }

    // Bus integration

    #[test]
    fn test_bus_sb_mapping() {
        let mut bus = Bus::default();

        for byte in 0u8..=255 {
            assert_eq!(bus.write_byte(0xFF01, byte), Some(()));

            assert_eq!(bus.read_byte(0xFF01), Some(byte));
        }
    }

    #[test]
    fn test_bus_sc_mapping() {
        let mut bus = Bus::default();

        for byte in 0u8..=255 {
            assert_eq!(bus.write_byte(0xFF02, byte), Some(()));

            assert_eq!(bus.read_byte(0xFF02), Some((byte & 0x81) | 0x7E));
        }
    }

    #[test]
    fn test_bus_serial_register_independence() {
        let mut bus = Bus::default();

        bus.write_byte(0xFF01, 0x42);
        bus.write_byte(0xFF02, 0x81);

        assert_eq!(bus.read_byte(0xFF01), Some(0x42));
        assert_eq!(bus.read_byte(0xFF02), Some(0xFF));

        bus.write_byte(0xFF01, 0xA5);

        assert_eq!(bus.read_byte(0xFF02), Some(0xFF));

        bus.write_byte(0xFF02, 0x00);

        assert_eq!(bus.read_byte(0xFF01), Some(0xA5));
        assert_eq!(bus.read_byte(0xFF02), Some(0x7E));
    }

    #[test]
    fn test_bus_serial_does_not_modify_interrupt_registers() {
        let mut bus = Bus::default();

        bus.write_byte(0xFF0F, 0x05);
        bus.write_byte(0xFFFF, 0x1F);

        bus.write_byte(0xFF01, 0x42);
        bus.write_byte(0xFF02, 0x81);

        assert_eq!(bus.read_byte(0xFF0F).unwrap() & 0x1F, 0x05);

        assert_eq!(bus.read_byte(0xFFFF).unwrap() & 0x1F, 0x1F);
    }

    // CPU integration

    #[test]
    fn test_cpu_serial_register_access() {
        let program = [
            0x3E, 0x42, // LD A, $42
            0xEA, 0x01, 0xFF, // LD ($FF01), A
            0x3E, 0x81, // LD A, $81
            0xEA, 0x02, 0xFF, // LD ($FF02), A
            0xFA, 0x01, 0xFF, // LD A, ($FF01)
        ];

        let mut cpu = make_cpu(&program);

        run_steps(&mut cpu, 5);

        assert_eq!((cpu.frontend_pairs()[0] >> 8) as u8, 0x42);

        assert_eq!(read_sb(&cpu), 0x42);
        assert_eq!(read_sc(&cpu), 0xFF);
    }

    #[test]
    fn test_cpu_serial_transfer_completion() {
        let program = [
            0xF3, // DI
            0x3E, 0x42, 0xEA, 0x01, 0xFF, // SB = $42
            0x3E, 0x81, 0xEA, 0x02, 0xFF, // SC = $81
        ];

        let mut cpu = make_cpu(&program);

        run_steps(&mut cpu, 5);

        assert_eq!(read_if(&cpu) & 0x08, 0);

        // The rest of the ROM contains NOP instructions.
        run_until_serial_interrupt(&mut cpu);

        assert_eq!(read_sb(&cpu), 0xFF);
        assert_eq!(read_sc(&cpu), 0x7F);
        assert_eq!(read_if(&cpu) & 0x08, 0x08);
    }

    #[test]
    fn test_cpu_serial_interrupt_independent_of_ie_ime() {
        let program = [
            0xF3, // DI
            0x3E, 0x00, 0xEA, 0xFF, 0xFF, // IE = $00
            0xEA, 0x0F, 0xFF, // IF = $00
            0x3E, 0x41, 0xEA, 0x01, 0xFF, 0x3E, 0x81, 0xEA, 0x02, 0xFF,
        ];

        let mut cpu = make_cpu(&program);

        run_steps(&mut cpu, 8);

        run_until_serial_interrupt(&mut cpu);

        assert_eq!(read_if(&cpu) & 0x08, 0x08);

        assert_eq!(cpu.frontend_bus().read_byte(0xFFFF).unwrap() & 0x1F, 0);

        assert!(!cpu.frontend_status().0);
    }

    #[test]
    fn test_cpu_serial_interrupt_preserves_other_if_bits() {
        let program = [
            0xF3, // DI
            0x3E, 0x15, 0xEA, 0x0F, 0xFF, // IF = $15
            0x3E, 0x42, 0xEA, 0x01, 0xFF, 0x3E, 0x81, 0xEA, 0x02, 0xFF,
        ];

        let mut cpu = make_cpu(&program);

        run_steps(&mut cpu, 7);

        run_until_serial_interrupt(&mut cpu);

        assert_eq!(read_if(&cpu) & 0x1D, 0x1D);
    }

    #[test]
    fn test_cpu_serial_continues_during_halt() {
        let program = [
            0xF3, // DI
            0x3E, 0x00, 0xEA, 0xFF, 0xFF, // IE = $00
            0xEA, 0x0F, 0xFF, // IF = $00
            0x3E, 0x42, 0xEA, 0x01, 0xFF, 0x3E, 0x81, 0xEA, 0x02, 0xFF, 0x76, // HALT
        ];

        let mut cpu = make_cpu(&program);

        run_steps(&mut cpu, 9);

        assert!(cpu.frontend_status().1);

        let pc = cpu.frontend_pc();

        run_until_serial_interrupt(&mut cpu);

        assert_eq!(read_sb(&cpu), 0xFF);
        assert_eq!(read_sc(&cpu), 0x7F);

        assert_eq!(cpu.frontend_pc(), pc);
        assert!(cpu.frontend_status().1);
    }

    #[test]
    fn test_cpu_serial_interrupt_vector() {
        let program = [
            0xF3, // DI
            0x3E, 0x00, 0xEA, 0x0F, 0xFF, // IF = $00
            0x3E, 0x08, 0xEA, 0xFF, 0xFF, // IE = $08
            0x3E, 0x42, 0xEA, 0x01, 0xFF, 0x3E, 0x81, 0xEA, 0x02, 0xFF, 0xFB, // EI
            0x00, // NOP
            0x76, // HALT
        ];

        let mut cpu = make_cpu(&program);

        run_steps(&mut cpu, 12);

        assert!(cpu.frontend_status().0);
        assert!(cpu.frontend_status().1);

        let return_pc = cpu.frontend_pc();
        let original_sp = cpu.frontend_sp();

        run_until_serial_interrupt(&mut cpu);

        cpu.frontend_step().unwrap();

        assert_eq!(cpu.frontend_pc(), 0x0058);
        assert_eq!(read_if(&cpu) & 0x08, 0);

        assert!(!cpu.frontend_status().0);
        assert!(!cpu.frontend_status().1);

        let sp = cpu.frontend_sp();

        assert_eq!(sp, original_sp.wrapping_sub(2));

        let low = cpu.frontend_bus().read_byte(sp).unwrap() as u16;

        let high = cpu.frontend_bus().read_byte(sp.wrapping_add(1)).unwrap() as u16;

        assert_eq!(low | (high << 8), return_pc);
    }
}
