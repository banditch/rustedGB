use crate::bus::{Bus, dma::DMA};

const DMA_REGISTER: u16 = 0xFF46;
const WRAM_START: u16 = 0xC000;
const OAM_START: u16 = 0xFE00;
const OAM_SIZE: usize = 160;

const EMPTY: u8 = 0x00;

// Helpers

fn create_bus() -> Bus {
    Bus::default()
}

fn fill_wram(bus: &mut Bus, start: u16, seed: u8) {
    for i in 0..OAM_SIZE {
        let value = seed.wrapping_add(i as u8);
        let _ = bus.write_byte(start + i as u16, value);
    }
}

fn clear_oam(bus: &mut Bus) {
    for i in 0..OAM_SIZE {
        let _ = bus.write_byte(OAM_START + i as u16, EMPTY);
    }
}

fn read_oam(bus: &mut Bus, index: usize) -> u8 {
    bus.read_byte(OAM_START + index as u16).unwrap()
}

fn start_dma(bus: &mut Bus, source: u8) {
    let _ = bus.write_byte(DMA_REGISTER, source);
}

fn assert_oam_prefix(bus: &mut Bus, copied: usize, seed: u8) {
    for i in 0..OAM_SIZE {
        let expected = if i < copied {
            seed.wrapping_add(i as u8)
        } else {
            EMPTY
        };

        assert_eq!(
            read_oam(bus, i),
            expected,
            "Unexpected OAM value at index {}",
            i
        );
    }
}

#[test]
fn dma_full_transfer() {
    let mut bus = create_bus();

    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);

    start_dma(&mut bus, 0xC0);

    bus.tick_dma(648);

    for i in 0..OAM_SIZE {
        let expected = bus.read_byte(WRAM_START + i as u16).unwrap();

        assert_eq!(
            read_oam(&mut bus, i),
            expected,
            "DMA transfer mismatch at index {}",
            i
        );
    }
}

#[test]
fn dma_initial_delay() {
    let mut bus = create_bus();
    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);
    start_dma(&mut bus, 0xC0);

    assert_oam_prefix(&mut bus, 0, 0x01);
    assert!(!bus.dma.is_active());
    bus.tick_dma(7);
    assert_oam_prefix(&mut bus, 0, 0x01);
    assert!(!bus.dma.cpu_access_blocked(OAM_START));
    bus.tick_dma(1);
    assert!(bus.dma.is_active());
    assert!(bus.dma.cpu_access_blocked(OAM_START));
    assert_oam_prefix(&mut bus, 1, 0x01);
    bus.tick_dma(3);
    assert_oam_prefix(&mut bus, 1, 0x01);
    bus.tick_dma(1);
    assert_oam_prefix(&mut bus, 2, 0x01);
}

#[test]
fn dma_copies_one_byte_per_4_cycles() {
    let mut bus = create_bus();

    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);

    start_dma(&mut bus, 0xC0);

    bus.tick_dma(4);

    assert_oam_prefix(&mut bus, 0, 0x01);

    for copied in 1..=OAM_SIZE {
        bus.tick_dma(3);

        // The next byte must not be copied early.
        assert_oam_prefix(&mut bus, copied - 1, 0x01);

        bus.tick_dma(1);

        // Exactly one additional byte must be copied.
        assert_oam_prefix(&mut bus, copied, 0x01);
    }
}

#[test]
fn dma_accumulates_cycles() {
    let mut bus = create_bus();

    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);

    start_dma(&mut bus, 0xC0);

    bus.tick_dma(2); // Total: 2
    assert_oam_prefix(&mut bus, 0, 0x01);

    bus.tick_dma(3); // Total: 5
    assert_oam_prefix(&mut bus, 0, 0x01);

    bus.tick_dma(2); // Total: 7
    assert_oam_prefix(&mut bus, 0, 0x01);

    bus.tick_dma(1); // Total: 8
    assert_oam_prefix(&mut bus, 1, 0x01);

    bus.tick_dma(2); // Total: 10
    assert_oam_prefix(&mut bus, 1, 0x01);

    bus.tick_dma(1); // Total: 11
    assert_oam_prefix(&mut bus, 1, 0x01);

    bus.tick_dma(1); // Total: 12
    assert_oam_prefix(&mut bus, 2, 0x01);

    bus.tick_dma(4); // Total: 16
    assert_oam_prefix(&mut bus, 3, 0x01);
}

#[test]
fn dma_multiple_bytes_per_tick() {
    let mut bus = create_bus();

    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);

    start_dma(&mut bus, 0xC0);

    // First byte at T-cycle 8, then nine more every four cycles.
    bus.tick_dma(44);

    assert_oam_prefix(&mut bus, 10, 0x01);

    // Five additional bytes.
    bus.tick_dma(20);

    assert_oam_prefix(&mut bus, 15, 0x01);

    // Five bytes and two remaining cycles.
    bus.tick_dma(22);

    assert_oam_prefix(&mut bus, 20, 0x01);

    // Complete the remaining byte.
    bus.tick_dma(2);

    assert_oam_prefix(&mut bus, 21, 0x01);
}

#[test]
fn dma_finishes_at_648_cycles() {
    let mut bus = create_bus();

    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);

    start_dma(&mut bus, 0xC0);

    // The last byte must not be copied yet.
    bus.tick_dma(643);

    assert_oam_prefix(&mut bus, 159, 0x01);
    assert!(bus.dma.is_active());

    // Complete the last byte.
    bus.tick_dma(1);

    assert_oam_prefix(&mut bus, 160, 0x01);
    assert!(bus.dma.is_active());
    bus.tick_dma(3);
    assert!(bus.dma.cpu_access_blocked(OAM_START));
    bus.tick_dma(1);
    assert!(!bus.dma.is_active());
    assert!(!bus.dma.cpu_access_blocked(OAM_START));

    // Modify OAM after DMA completion.
    let _ = bus.write_byte(OAM_START, 0xFF);

    // DMA must no longer modify OAM.
    bus.tick_dma(644);

    assert_eq!(read_oam(&mut bus, 0), 0xFF);

    for i in 1..OAM_SIZE {
        assert_eq!(read_oam(&mut bus, i), 0x01 + i as u8);
    }
}

#[test]
fn dma_restart() {
    let mut bus = create_bus();
    const SECOND_SOURCE: u16 = 0xD000;

    fill_wram(&mut bus, WRAM_START, 0x01);
    fill_wram(&mut bus, SECOND_SOURCE, 0x40);
    clear_oam(&mut bus);
    start_dma(&mut bus, 0xC0);
    bus.tick_dma(18);
    assert_oam_prefix(&mut bus, 3, 0x01);

    start_dma(&mut bus, 0xD0);
    assert_oam_prefix(&mut bus, 3, 0x01);
    assert!(bus.dma.is_active());

    // The old transfer continues during the restart delay.
    bus.tick_dma(7);
    assert_oam_prefix(&mut bus, 5, 0x01);
    assert!(bus.dma.cpu_access_blocked(OAM_START));
    bus.tick_dma(1);
    assert!(bus.dma.is_active());

    // First byte from the new source at the end of startup.
    assert_eq!(read_oam(&mut bus, 0), 0x40);
    assert_eq!(read_oam(&mut bus, 1), 0x02);
    assert_eq!(read_oam(&mut bus, 2), 0x03);
    assert_eq!(read_oam(&mut bus, 3), 0x04);
    assert_eq!(read_oam(&mut bus, 4), 0x05);
    assert_eq!(read_oam(&mut bus, 5), EMPTY);

    bus.tick_dma(4);
    assert_eq!(read_oam(&mut bus, 1), 0x41);
    assert_eq!(read_oam(&mut bus, 2), 0x03);

    bus.tick_dma(632);
    assert_oam_prefix(&mut bus, 160, 0x40);
    assert!(bus.dma.is_active());
    bus.tick_dma(4);
    assert!(!bus.dma.is_active());
}

#[test]
fn dma_does_not_overrun_oam() {
    let mut bus = create_bus();

    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);

    start_dma(&mut bus, 0xC0);

    // Supply more cycles than the transfer requires.
    // DMA must stop before attempting to write OAM[160].
    bus.tick_dma(1000);

    assert_oam_prefix(&mut bus, 160, 0x01);
    assert!(!bus.dma.is_active());

    // Additional ticks must not resume the transfer.
    bus.tick_dma(1000);
    bus.tick_dma(1000);

    assert_oam_prefix(&mut bus, 160, 0x01);

    // Verify that a new transfer resets the index.
    fill_wram(&mut bus, WRAM_START, 0x40);

    start_dma(&mut bus, 0xC0);

    bus.tick_dma(1000);

    assert_oam_prefix(&mut bus, 160, 0x40);
    assert!(!bus.dma.is_active());
}

#[test]
fn dma_inactive_does_nothing() {
    let mut bus = create_bus();

    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);

    // DMA has not been started.
    bus.tick_dma(1000);

    assert_oam_prefix(&mut bus, 0, 0x01);
    assert!(!bus.dma.is_active());

    // Inactive ticks must not accumulate cycles.
    start_dma(&mut bus, 0xC0);

    bus.tick_dma(4);

    assert_oam_prefix(&mut bus, 0, 0x01);

    bus.tick_dma(4);

    assert_oam_prefix(&mut bus, 1, 0x01);
}

#[test]
fn dma_unsupported_source_returns_ff() {
    let mut bus = create_bus();

    clear_oam(&mut bus);

    // External cartridge RAM is not supported yet.
    assert_eq!(bus.read_byte(0xA000), None);

    start_dma(&mut bus, 0xA0);

    // Startup delay.
    bus.tick_dma(4);

    assert_eq!(read_oam(&mut bus, 0), EMPTY);
    assert!(!bus.dma.is_active());

    // The unsupported read must produce 0xFF.
    bus.tick_dma(4);

    assert_eq!(read_oam(&mut bus, 0), 0xFF);
    assert_eq!(read_oam(&mut bus, 1), EMPTY);

    // The transfer must continue normally.
    bus.tick_dma(4);

    assert_eq!(read_oam(&mut bus, 0), 0xFF);
    assert_eq!(read_oam(&mut bus, 1), 0xFF);
    assert_eq!(read_oam(&mut bus, 2), EMPTY);

    assert!(bus.dma.is_active());
}

#[test]
fn dma_unsupported_source_completes() {
    let mut bus = create_bus();

    clear_oam(&mut bus);

    // Verify that the entire source region is unsupported.
    for i in 0..OAM_SIZE {
        assert_eq!(bus.read_byte(0xA000 + i as u16), None);
    }

    start_dma(&mut bus, 0xA0);

    // Transfer the first 159 bytes.
    bus.tick_dma(643);

    assert!(bus.dma.is_active());

    for i in 0..159 {
        assert_eq!(read_oam(&mut bus, i), 0xFF);
    }

    assert_eq!(read_oam(&mut bus, 159), EMPTY);

    // Complete the final byte.
    bus.tick_dma(1);

    assert!(bus.dma.is_active());
    bus.tick_dma(4);
    assert!(!bus.dma.is_active());

    for i in 0..OAM_SIZE {
        assert_eq!(
            read_oam(&mut bus, i),
            0xFF,
            "Unexpected fallback value at OAM index {}",
            i
        );
    }

    // Verify that DMA remains inactive.
    bus.write_byte(OAM_START, 0x12).unwrap();

    bus.tick_dma(1000);

    assert_eq!(read_oam(&mut bus, 0), 0x12);
    assert!(!bus.dma.is_active());
}

#[test]
fn dma_cycle_accumulator_no_overflow() {
    let mut bus = create_bus();

    fill_wram(&mut bus, WRAM_START, 0x01);
    clear_oam(&mut bus);

    start_dma(&mut bus, 0xC0);

    // Accumulate seven cycles without copying any bytes.
    bus.tick_dma(7);

    assert_oam_prefix(&mut bus, 0, 0x01);
    assert!(!bus.dma.is_active());

    // 7 + u16::MAX exceeds the capacity of a u16.
    bus.tick_dma(u16::MAX);

    // DMA must complete without overflowing the accumulator.
    assert_oam_prefix(&mut bus, 160, 0x01);
    assert!(!bus.dma.is_active());

    // Additional ticks must not restart DMA.
    bus.tick_dma(u16::MAX);

    assert_oam_prefix(&mut bus, 160, 0x01);
    assert!(!bus.dma.is_active());

    // Verify that a new transfer resets the accumulator.
    fill_wram(&mut bus, WRAM_START, 0x40);

    start_dma(&mut bus, 0xC0);

    bus.tick_dma(7);

    assert_oam_prefix(&mut bus, 160, 0x01);

    bus.tick_dma(1);

    assert_eq!(read_oam(&mut bus, 0), 0x40);
    assert_eq!(read_oam(&mut bus, 1), 0x02);

    bus.tick_dma(640);

    assert_oam_prefix(&mut bus, 160, 0x40);
    assert!(!bus.dma.is_active());
}
