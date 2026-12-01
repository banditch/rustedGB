use super::*;

// Compare interrupt IDs without requiring PartialEq on IntType.
fn pending_ids(cpu: &Cpu) -> Vec<u8> {
    cpu.pending()
        .expect("pending() should succeed")
        .into_iter()
        .map(|interrupt| interrupt as u8)
        .collect()
}

#[test]
fn test_pending_no_interrupts() {
    let cpu = Cpu::default();
    assert!(pending_ids(&cpu).is_empty());
}

#[test]
fn test_pending_each_interrupt() {
    for bit in 0..5u8 {
        let mut cpu = Cpu::default();
        let mask = 1u8 << bit;

        assert_eq!(cpu.bus.write_byte(0xFFFF, mask), Some(()));
        assert_eq!(cpu.bus.write_byte(0xFF0F, mask), Some(()));
        assert_eq!(
            pending_ids(&cpu),
            vec![bit],
            "Interrupt bit {bit} was not detected"
        );
    }
}

#[test]
fn test_pending_requires_both_ie_and_if() {
    let mut cpu = Cpu::default();

    // VBlank enabled, Timer requested.
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0100), Some(()));
    assert!(pending_ids(&cpu).is_empty());

    // Enable Timer too.
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0101), Some(()));
    assert_eq!(pending_ids(&cpu), vec![2]);
}

#[test]
fn test_pending_multiple_interrupts_priority_order() {
    let mut cpu = Cpu::default();

    // All five interrupts enabled.
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0001_1111), Some(()));

    // VBlank, LCD STAT, and Joypad requested.
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0001_0011), Some(()));
    assert_eq!(pending_ids(&cpu), vec![0, 1, 4]);
}

#[test]
fn test_pending_ignores_unused_bits() {
    let mut cpu = Cpu::default();

    // Only bits 5, 6, and 7 are set.
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b1110_0000), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b1110_0000), Some(()));
    assert!(pending_ids(&cpu).is_empty());
}

#[test]
fn test_pending_independent_of_ime() {
    let mut cpu = Cpu::default();

    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0101), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0101), Some(()));

    cpu.ime.0 = false;
    assert_eq!(pending_ids(&cpu), vec![0, 2]);

    cpu.ime.0 = true;
    assert_eq!(pending_ids(&cpu), vec![0, 2]);
}

#[test]
fn test_pending_does_not_clear_requests() {
    let mut cpu = Cpu::default();

    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0001_0001), Some(()));

    assert_eq!(pending_ids(&cpu), vec![0]);

    // Checking pending interrupts must not modify IE or IF.
    assert_eq!(cpu.bus.read_byte(0xFFFF), Some(0b0000_0001));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_0001));
}

#[test]
fn test_service_all_interrupts() {
    let cases = [
        (IntType::VBlank, 0u8, 0x0040u16),
        (IntType::LCDStat, 1, 0x0048),
        (IntType::Timer, 2, 0x0050),
        (IntType::Serial, 3, 0x0058),
        (IntType::Joypad, 4, 0x0060),
    ];

    for (interrupt, bit, vector) in cases {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC123;
        cpu.sp = 0xD000;
        cpu.halted = true;
        cpu.ime.0 = true;
        cpu.ime.1 = true;

        // Enable and request all five interrupts.
        assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0001_1111), Some(()));
        assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0001_1111), Some(()));

        assert!(cpu.service(interrupt).is_ok());

        // Jump to the correct interrupt vector.
        assert_eq!(cpu.pc, vector);

        // Stack pointer decreases by two.
        assert_eq!(cpu.sp, 0xCFFE);

        // Original PC is stored little-endian.
        assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x23));
        assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC1));

        // IME and delayed enable are disabled.
        assert!(!cpu.ime.0);
        assert!(!cpu.ime.1);

        // CPU leaves HALT.
        assert!(!cpu.halted);

        // Only the serviced interrupt is cleared.
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_1111 & !(1u8 << bit)));

        // IE must remain unchanged.
        assert_eq!(cpu.bus.read_byte(0xFFFF), Some(0b0001_1111));
    }
}

#[test]
fn test_service_first_stack_write_error() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC123;
    cpu.sp = 0xFEA1;
    cpu.halted = true;
    cpu.ime.0 = true;
    cpu.ime.1 = true;

    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0001_1111), Some(()));

    // The first push targets 0xFEA0, which is unusable memory.
    assert_eq!(cpu.bus.write_byte(0xFEA0, 0xC1), None);

    assert_eq!(
        cpu.service(IntType::VBlank).unwrap_err().kind(),
        std::io::ErrorKind::Unsupported
    );

    // SP was decremented before the failed first write.
    assert_eq!(cpu.sp, 0xFEA0);

    // PC was not redirected.
    assert_eq!(cpu.pc, 0xC123);

    // IME was disabled at the beginning.
    assert!(!cpu.ime.0);
    assert!(!cpu.ime.1);

    // IF was already updated before the failure.
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_1110));

    // Service did not reach the HALT reset.
    assert!(cpu.halted);
}

#[test]
fn test_service_second_stack_write_error() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC123;
    cpu.sp = 0xFF81;
    cpu.ime.0 = true;
    cpu.ime.1 = true;

    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0001_1111), Some(()));

    // The high byte can be written to HRAM at 0xFF80.
    // The low byte would be written to unmapped I/O at 0xFF7F.
    assert_eq!(cpu.bus.read_byte(0xFF80), Some(0x00));
    assert_eq!(cpu.bus.write_byte(0xFF7F, 0x23), None);

    assert_eq!(
        cpu.service(IntType::Timer).unwrap_err().kind(),
        std::io::ErrorKind::Unsupported
    );

    // Both decrements happened.
    assert_eq!(cpu.sp, 0xFF7F);

    // High byte of PC was written successfully before the error.
    assert_eq!(cpu.bus.read_byte(0xFF80), Some(0xC1));

    // PC was not redirected after the error.
    assert_eq!(cpu.pc, 0xC123);
    assert!(!cpu.ime.0);
    assert!(!cpu.ime.1);

    // Timer request was cleared before the error.
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_1011));
}

#[test]
fn test_highest_priority() {
    let cpu = Cpu::default();

    assert_eq!(cpu.highest(vec![]).map(|i| i as u8), None);
    assert_eq!(cpu.highest(vec![IntType::Timer]).map(|i| i as u8), Some(2));
    assert_eq!(
        cpu.highest(vec![IntType::VBlank, IntType::Timer, IntType::Joypad])
            .map(|i| i as u8),
        Some(0)
    );
}

#[test]
fn test_handle_no_pending_interrupts() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC123;
    cpu.sp = 0xD000;
    cpu.halted = true;
    cpu.ime.0 = true;

    // Different interrupt bits: no enabled request.
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0100), Some(()));

    assert!(cpu.handle().is_ok());
    assert_eq!(cpu.pc, 0xC123);
    assert_eq!(cpu.sp, 0xD000);
    assert!(cpu.halted);
    assert!(cpu.ime.0);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0000_0100));
}

#[test]
fn test_handle_ime_disabled_wakes_halt() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC123;
    cpu.sp = 0xD000;
    cpu.halted = true;
    cpu.ime.0 = false;

    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0101), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0101), Some(()));

    assert!(cpu.handle().is_ok());

    // Wakes from HALT without servicing interrupts.
    assert!(!cpu.halted);
    assert!(!cpu.ime.0);
    assert_eq!(cpu.pc, 0xC123);
    assert_eq!(cpu.sp, 0xD000);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0000_0101));
}

#[test]
fn test_handle_services_highest_priority() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC123;
    cpu.sp = 0xD000;
    cpu.halted = true;
    cpu.ime.0 = true;
    cpu.ime.1 = true;

    // Enable every interrupt.
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0001_1111), Some(()));

    // Request VBlank, Timer, and Joypad.
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0001_0101), Some(()));

    assert!(cpu.handle().is_ok());

    // VBlank has the highest priority.
    assert_eq!(cpu.pc, 0x0040);

    // Old PC was pushed onto the stack.
    assert_eq!(cpu.sp, 0xCFFE);
    assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x23));
    assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC1));

    // Interrupt servicing disables IME.
    assert!(!cpu.ime.0);
    assert!(!cpu.ime.1);
    assert!(!cpu.halted);

    // Only VBlank request was cleared.
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_0100));

    // All interrupts remain enabled in IE.
    assert_eq!(cpu.bus.read_byte(0xFFFF), Some(0b0001_1111));
}

#[test]
fn test_handle_propagates_service_error() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC123;
    cpu.sp = 0xFEA1;
    cpu.ime.0 = true;

    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

    // The first stack write attempts unusable memory at 0xFEA0.
    assert_eq!(cpu.bus.write_byte(0xFEA0, 0xC1), None);
    assert_eq!(cpu.handle().unwrap_err().kind(), ErrorKind::Unsupported);

    assert_eq!(cpu.pc, 0xC123);
    assert_eq!(cpu.sp, 0xFEA0);
    assert!(!cpu.ime.0);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0x00));
}
