use super::*;

const VRAM_START: u16 = 0x8000;
const VRAM_END: u16 = 0x9FFF;
const OAM_START: u16 = 0xFE00;
const OAM_END: u16 = 0xFE9F;

const LCDC: u16 = 0xFF40;
const STAT: u16 = 0xFF41;
const DMA_REGISTER: u16 = 0xFF46;

// Helpers

fn create_cpu() -> Cpu {
    let mut cpu = Cpu::default();

    cpu.bus.write_byte(VRAM_START, 0x12).unwrap();
    cpu.bus.write_byte(OAM_START, 0x34).unwrap();

    cpu
}

fn enable_lcd(cpu: &mut Cpu) {
    cpu.bus.write_byte(LCDC, 0x80).unwrap();
}

fn current_mode(cpu: &Cpu) -> u8 {
    cpu.bus.read_byte(STAT).unwrap() & 0x03
}

fn assert_access(cpu: &mut Cpu, addr: u16, accessible: bool) {
    let original = cpu.bus.read_byte(addr).unwrap();
    let new_value = original ^ 0xFF;

    // Check CPU read.
    let expected_read = if accessible { original } else { 0xFF };

    assert_eq!(
        cpu.read_mem(addr),
        Some(expected_read),
        "Unexpected CPU read at {:#06X}",
        addr
    );

    // Check CPU write.
    assert_eq!(cpu.write_mem(addr, new_value), Some(()));

    // Inspect actual memory, bypassing CPU restrictions.
    let expected_memory = if accessible { new_value } else { original };

    assert_eq!(
        cpu.bus.read_byte(addr),
        Some(expected_memory),
        "Unexpected memory content at {:#06X}",
        addr
    );
}

// Tests

#[test]
fn ppu_mode_0_memory_access() {
    let mut cpu = create_cpu();

    enable_lcd(&mut cpu);

    // Advance to HBlank.
    cpu.bus.ppu.tick(252);

    assert_eq!(current_mode(&cpu), 0);

    assert!(cpu.bus.ppu.is_vram_accessible());
    assert!(cpu.bus.ppu.is_oam_accessible());

    assert_access(&mut cpu, VRAM_START, true);
    assert_access(&mut cpu, OAM_START, true);

    assert_eq!(current_mode(&cpu), 0);
}

#[test]
fn ppu_mode_1_memory_access() {
    let mut cpu = create_cpu();

    enable_lcd(&mut cpu);

    // Advance to the beginning of VBlank.
    for _ in 0..144 {
        cpu.bus.ppu.tick(456);
    }

    assert_eq!(cpu.bus.ppu.ly, 144);
    assert_eq!(current_mode(&cpu), 1);

    assert!(cpu.bus.ppu.is_vram_accessible());
    assert!(cpu.bus.ppu.is_oam_accessible());

    assert_access(&mut cpu, VRAM_START, true);
    assert_access(&mut cpu, OAM_START, true);

    assert_eq!(current_mode(&cpu), 1);
}

#[test]
fn ppu_mode_2_memory_access() {
    let mut cpu = create_cpu();

    enable_lcd(&mut cpu);

    // Enabling LCD starts OAM scan.
    assert_eq!(current_mode(&cpu), 2);

    assert!(cpu.bus.ppu.is_vram_accessible());
    assert!(!cpu.bus.ppu.is_oam_accessible());

    // VRAM remains accessible during OAM scan.
    assert_access(&mut cpu, VRAM_START, true);

    // CPU access to OAM is blocked.
    assert_access(&mut cpu, OAM_START, false);

    assert_eq!(current_mode(&cpu), 2);
}

#[test]
fn ppu_mode_3_memory_access() {
    let mut cpu = create_cpu();

    enable_lcd(&mut cpu);

    // Advance to pixel transfer.
    cpu.bus.ppu.tick(80);

    assert_eq!(current_mode(&cpu), 3);

    assert!(!cpu.bus.ppu.is_vram_accessible());
    assert!(!cpu.bus.ppu.is_oam_accessible());

    assert_access(&mut cpu, VRAM_START, false);
    assert_access(&mut cpu, OAM_START, false);

    assert_eq!(current_mode(&cpu), 3);
}

#[test]
fn ppu_lcd_disabled_memory_access() {
    let mut cpu = create_cpu();

    enable_lcd(&mut cpu);

    cpu.bus.ppu.tick(80);

    assert_eq!(current_mode(&cpu), 3);

    // Both regions are blocked before disabling LCD.
    assert_access(&mut cpu, VRAM_START, false);
    assert_access(&mut cpu, OAM_START, false);

    // Disable LCD through the CPU.
    assert_eq!(cpu.write_mem(LCDC, 0x00), Some(()));

    assert_eq!(current_mode(&cpu), 0);

    assert!(cpu.bus.ppu.is_vram_accessible());
    assert!(cpu.bus.ppu.is_oam_accessible());

    // Both regions become accessible immediately.
    assert_access(&mut cpu, VRAM_START, true);
    assert_access(&mut cpu, OAM_START, true);

    // Disabled LCD must not advance.
    assert_eq!(cpu.bus.ppu.ly, 0);
    assert_eq!(cpu.bus.ppu.t, 0);
}

#[test]
fn ppu_memory_access_boundaries() {
    let mut cpu = create_cpu();

    cpu.bus.write_byte(VRAM_END, 0x56).unwrap();
    cpu.bus.write_byte(OAM_END, 0x78).unwrap();

    enable_lcd(&mut cpu);

    cpu.bus.ppu.tick(80);

    assert_eq!(current_mode(&cpu), 3);

    // Both inclusive boundaries must be blocked.
    assert_access(&mut cpu, VRAM_START, false);
    assert_access(&mut cpu, VRAM_END, false);

    assert_access(&mut cpu, OAM_START, false);
    assert_access(&mut cpu, OAM_END, false);

    // Addresses outside VRAM and OAM must not be
    // blocked by PPU restrictions.
    let unrestricted_addresses: [u16; 8] = [
        0x7FFF, 0xA000, 0xC000, 0xFDFF, 0xFEA0, 0xFF40, 0xFF80, 0xFFFF,
    ];

    for addr in unrestricted_addresses {
        assert!(
            !cpu.is_ppu_access_blocked(addr),
            "Unexpected PPU restriction at {:#06X}",
            addr
        );
    }

    // Verify actual CPU access to supported regions.
    assert_access(&mut cpu, 0xC000, true);
    assert_access(&mut cpu, 0xFDFF, true);
    assert_access(&mut cpu, 0xFF80, true);

    assert_eq!(current_mode(&cpu), 3);
}

#[test]
fn ppu_memory_access_mode_transition() {
    let mut cpu = create_cpu();

    enable_lcd(&mut cpu);

    // Mode 2: four cycles before mode 3.
    cpu.bus.ppu.tick(72);

    assert_eq!(current_mode(&cpu), 2);
    assert!(cpu.bus.ppu.is_vram_accessible());

    // The memory access consumes four cycles.
    // Mode 3 starts before the actual read.
    assert_eq!(cpu.read_mem(VRAM_START), Some(0xFF));

    assert_eq!(cpu.bus.ppu.t, 80);
    assert_eq!(current_mode(&cpu), 3);

    // Advance to four cycles before HBlank.
    cpu.bus.ppu.tick(168);

    assert_eq!(cpu.bus.ppu.t, 248);
    assert_eq!(current_mode(&cpu), 3);

    // The read crosses into mode 0.
    assert_eq!(cpu.read_mem(VRAM_START), Some(0x12));

    assert_eq!(cpu.bus.ppu.t, 252);
    assert_eq!(current_mode(&cpu), 0);

    // OAM is also accessible during HBlank.
    assert_eq!(cpu.read_mem(OAM_START), Some(0x34));

    // Advance to four cycles before the next scanline.
    cpu.bus.ppu.tick(196);

    assert_eq!(cpu.bus.ppu.t, 452);
    assert_eq!(current_mode(&cpu), 0);

    // The write crosses into mode 2 and is blocked.
    assert_eq!(cpu.write_mem(OAM_START, 0xAB), Some(()));

    assert_eq!(cpu.bus.ppu.ly, 1);
    assert_eq!(cpu.bus.ppu.t, 0);
    assert_eq!(current_mode(&cpu), 2);

    // Actual OAM content must remain unchanged.
    assert_eq!(cpu.bus.read_byte(OAM_START), Some(0x34));

    // VRAM remains accessible in mode 2.
    assert_eq!(cpu.read_mem(VRAM_START), Some(0x12));
}

#[test]
fn ppu_dma_bypasses_oam_restrictions() {
    let mut cpu = create_cpu();

    // Initialize DMA source in VRAM.
    cpu.bus.write_byte(0x8000, 0x11).unwrap();
    cpu.bus.write_byte(0x8001, 0x22).unwrap();
    cpu.bus.write_byte(0x8002, 0x33).unwrap();

    enable_lcd(&mut cpu);

    // Enter mode 3, where CPU access to both
    // VRAM and OAM is blocked.
    cpu.bus.ppu.tick(80);

    assert_eq!(current_mode(&cpu), 3);

    assert!(!cpu.bus.ppu.is_vram_accessible());
    assert!(!cpu.bus.ppu.is_oam_accessible());

    // Verify PPU restrictions before starting DMA.
    assert_eq!(cpu.read_mem(VRAM_START), Some(0xFF));
    assert_eq!(cpu.read_mem(OAM_START), Some(0xFF));

    // Start DMA from VRAM.
    assert_eq!(cpu.write_mem(DMA_REGISTER, 0x80), Some(()));

    assert!(!cpu.bus.dma.is_active());

    // DMA startup delay.
    cpu.read_mem(0xFF80).unwrap();

    assert_eq!(cpu.bus.read_byte(OAM_START), Some(0x34));

    // Advance DMA through CPU accesses to HRAM.
    for _ in 0..4 {
        cpu.read_mem(0xFF80).unwrap();
    }

    // PPU is still in mode 3.
    assert_eq!(current_mode(&cpu), 3);

    // DMA can access VRAM and write to OAM
    // despite CPU memory restrictions.
    assert_eq!(cpu.bus.read_byte(0xFE00), Some(0x11));
    assert_eq!(cpu.bus.read_byte(0xFE01), Some(0x22));
    assert_eq!(cpu.bus.read_byte(0xFE02), Some(0x33));

    // CPU access remains blocked.
    assert_eq!(cpu.read_mem(OAM_START), Some(0xFF));

    assert!(cpu.bus.dma.is_active());
}

// OAM corruption at CPU M-cycle boundaries.
fn cpu_oam_pattern() -> [u8; 160] {
    std::array::from_fn(|i| (i as u8).wrapping_mul(73).wrapping_add(19))
}

fn cpu_oam_program(opcode: u8) -> Cpu {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC000;
    cpu.bus.write_byte(0xC000, opcode).unwrap();
    cpu.bus.ppu.oam = cpu_oam_pattern();
    enable_lcd(&mut cpu);
    cpu.bus.ppu.tick(4);
    assert_eq!(cpu.bus.ppu.t, 8);
    cpu
}

#[test]
fn cpu_oam_corruption_inc_dec_16() {
    for (opcode, value, result) in [(0x13, 0xFEFF, 0xFF00), (0x1B, 0xFE00, 0xFDFF)] {
        let mut cpu = cpu_oam_program(opcode);
        cpu.reg.set_pair(ux::u3::new(4), value);
        let mut expected = cpu_oam_pattern();
        expected[32..40].copy_from_slice(&[0x2B, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

        assert_eq!(cpu.step().unwrap(), 8);
        assert_eq!(cpu.bus.ppu.t, 16);
        assert_eq!(cpu.bus.ppu.oam, expected);
        assert_eq!(cpu.reg.get_pair(ux::u3::new(4)), result);
    }
}

#[test]
fn cpu_oam_corruption_push() {
    let mut cpu = cpu_oam_program(0xC5);
    cpu.sp = 0xFEF0;
    let mut expected = cpu_oam_pattern();
    expected[32..40].copy_from_slice(&[0x2B, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
    expected[40..48].copy_from_slice(&[0x2B, 0x5C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
    expected[48..56].copy_from_slice(&[0x0B, 0x5C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

    assert_eq!(cpu.step().unwrap(), 16);
    assert_eq!(cpu.bus.ppu.t, 24);
    assert_eq!(cpu.bus.ppu.oam, expected);
    assert_eq!(cpu.sp, 0xFEEE);
}

#[test]
fn cpu_oam_corruption_pop() {
    let mut cpu = cpu_oam_program(0xC1);
    cpu.sp = 0xFE00;
    let mut expected = cpu_oam_pattern();
    expected[16..24].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
    expected[24..32].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
    expected[32..40].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
    expected[40..48].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

    assert_eq!(cpu.step().unwrap(), 12);
    assert_eq!(cpu.bus.ppu.t, 20);
    assert_eq!(cpu.bus.ppu.oam, expected);
    assert_eq!(cpu.sp, 0xFE02);
    assert_eq!(cpu.reg.get_pair(ux::u3::new(2)), 0xFFFF);
}

#[test]
fn cpu_oam_corruption_hl_read_idu() {
    for (opcode, result) in [(0x2A, 0xFE01), (0x3A, 0xFDFF)] {
        let mut cpu = cpu_oam_program(opcode);
        cpu.reg.set_pair(ux::u3::new(6), 0xFE00);
        let mut expected = cpu_oam_pattern();
        expected[16..24].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
        expected[24..32].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);
        expected[32..40].copy_from_slice(&[0xAB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

        assert_eq!(cpu.step().unwrap(), 8);
        assert_eq!(cpu.bus.ppu.t, 16);
        assert_eq!(cpu.bus.ppu.oam, expected);
        assert_eq!(cpu.reg.get_pair(ux::u3::new(6)), result);
        assert_eq!(cpu.reg.get_reg(ux::u3::new(0)), 0xFF);
    }
}

#[test]
fn cpu_oam_corruption_hl_write_idu() {
    for (opcode, result) in [(0x22, 0xFE01), (0x32, 0xFDFF)] {
        let mut cpu = cpu_oam_program(opcode);
        cpu.reg.set_pair(ux::u3::new(6), 0xFE00);
        let mut expected = cpu_oam_pattern();
        expected[32..40].copy_from_slice(&[0x2B, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

        assert_eq!(cpu.step().unwrap(), 8);
        assert_eq!(cpu.bus.ppu.t, 16);
        assert_eq!(cpu.bus.ppu.oam, expected);
        assert_eq!(cpu.reg.get_pair(ux::u3::new(6)), result);
    }
}

#[test]
fn cpu_oam_corruption_plain_read() {
    let mut cpu = cpu_oam_program(0x7E);
    cpu.reg.set_pair(ux::u3::new(6), 0xFE00);
    let mut expected = cpu_oam_pattern();
    expected[32..40].copy_from_slice(&[0xEB, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

    assert_eq!(cpu.step().unwrap(), 8);
    assert_eq!(cpu.bus.ppu.t, 16);
    assert_eq!(cpu.bus.ppu.oam, expected);
    assert_eq!(cpu.reg.get_reg(ux::u3::new(0)), 0xFF);
}

#[test]
fn cpu_oam_corruption_plain_write() {
    let mut cpu = cpu_oam_program(0x77);
    cpu.reg.set_pair(ux::u3::new(6), 0xFE00);
    let mut expected = cpu_oam_pattern();
    expected[32..40].copy_from_slice(&[0x2B, 0x7C, 0x7D, 0xC6, 0x0F, 0x58, 0xA1, 0xEA]);

    assert_eq!(cpu.step().unwrap(), 8);
    assert_eq!(cpu.bus.ppu.t, 16);
    assert_eq!(cpu.bus.ppu.oam, expected);
}

#[test]
fn cpu_oam_corruption_inc_at_mode_boundary() {
    for (initial_dot, corrupts) in [(72, false), (68, true)] {
        let mut cpu = cpu_oam_program(0x13);
        cpu.reg.set_pair(ux::u3::new(4), 0xFE00);
        cpu.bus.ppu.tick(initial_dot - 8);
        let mut expected = cpu_oam_pattern();
        if corrupts {
            expected[152..160].copy_from_slice(&[0x63, 0xB4, 0xB5, 0xFE, 0x47, 0x90, 0xD9, 0x22]);
        }
        assert_eq!(cpu.step().unwrap(), 8);
        assert_eq!(cpu.bus.ppu.t, initial_dot + 8);
        assert_eq!(cpu.bus.ppu.oam, expected);
    }
}
