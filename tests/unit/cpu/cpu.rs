use super::*;
use ::ux::*;

#[test]
fn test_cpu_default() {
    let cpu = Cpu::default();

    assert_eq!(cpu.pc, 0x0000);
    assert_eq!(cpu.sp, 0x0000);
    assert_eq!(cpu.reg.get_pair(ux::u3::new(0)), 0x0000);
}

#[test]
fn test_set_pc() {
    let mut cpu = Cpu::default();

    cpu.set_pc(0x4000);

    assert_eq!(cpu.pc, 0x4000);
}

#[test]
fn test_add_pc() {
    let mut cpu = Cpu::default();

    cpu.set_pc(0x0100);
    cpu.add_pc(3);

    assert_eq!(cpu.pc, 0x0103);
}

#[test]
fn test_pc_overflow() {
    let mut cpu = Cpu::default();

    cpu.set_pc(0xFFFF);
    cpu.add_pc(1);

    assert_eq!(cpu.pc, 0x0000);
}

#[test]
fn test_pc_wrapping_multiple_bytes() {
    let mut cpu = Cpu::default();

    cpu.set_pc(0xFFFE);
    cpu.add_pc(3);

    assert_eq!(cpu.pc, 0x0001);
}

#[test]
fn test_set_sp() {
    let mut cpu = Cpu::default();

    cpu.set_sp(0xFFFE);

    assert_eq!(cpu.sp, 0xFFFE);
}

#[test]
fn test_sp_increment() {
    let mut cpu = Cpu::default();

    cpu.set_sp(0xFFFC);
    cpu.inc_dec_sp(2, true);

    assert_eq!(cpu.sp, 0xFFFE);
}

#[test]
fn test_sp_decrement() {
    let mut cpu = Cpu::default();

    cpu.set_sp(0xFFFE);
    cpu.inc_dec_sp(2, false);

    assert_eq!(cpu.sp, 0xFFFC);
}

#[test]
fn test_sp_overflow() {
    let mut cpu = Cpu::default();

    cpu.set_sp(0xFFFF);
    cpu.inc_dec_sp(1, true);

    assert_eq!(cpu.sp, 0x0000);
}

#[test]
fn test_sp_underflow() {
    let mut cpu = Cpu::default();

    cpu.set_sp(0x0000);
    cpu.inc_dec_sp(1, false);

    assert_eq!(cpu.sp, 0xFFFF);
}

#[test]
fn test_sp_wrapping_multiple_bytes() {
    let mut cpu = Cpu::default();

    cpu.set_sp(0x0001);
    cpu.inc_dec_sp(3, false);

    assert_eq!(cpu.sp, 0xFFFE);
}

#[test]
fn test_pc_sp_independence() {
    let mut cpu = Cpu::default();

    cpu.set_pc(0x1234);
    cpu.set_sp(0xFFFE);

    cpu.add_pc(2);

    assert_eq!(cpu.pc, 0x1236);
    assert_eq!(cpu.sp, 0xFFFE);

    cpu.inc_dec_sp(2, false);

    assert_eq!(cpu.pc, 0x1236);
    assert_eq!(cpu.sp, 0xFFFC);
}

#[test]
fn test_fetch_byte() {
    let mut cpu = Cpu::default();

    cpu.bus.write_byte(0xC000, 0x42);
    cpu.set_pc(0xC000);

    assert_eq!(cpu.fetch().unwrap(), 0x42);
    assert_eq!(cpu.pc, 0xC001);
}

#[test]
fn test_fetch_consecutive_bytes() {
    let mut cpu = Cpu::default();

    cpu.bus.write_byte(0xC000, 0x12);
    cpu.bus.write_byte(0xC001, 0x34);
    cpu.bus.write_byte(0xC002, 0x56);

    cpu.set_pc(0xC000);

    assert_eq!(cpu.fetch().unwrap(), 0x12);
    assert_eq!(cpu.pc, 0xC001);

    assert_eq!(cpu.fetch().unwrap(), 0x34);
    assert_eq!(cpu.pc, 0xC002);

    assert_eq!(cpu.fetch().unwrap(), 0x56);
    assert_eq!(cpu.pc, 0xC003);
}

#[test]
fn test_fetch_unsupported_address() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xA000;

    assert_eq!(cpu.fetch().unwrap_err().kind(), ErrorKind::InvalidData);
    assert_eq!(cpu.pc, 0xA000);
}

#[test]
fn test_fetch_wram_echo() {
    let mut cpu = Cpu::default();

    cpu.bus.write_byte(0xC123, 0xAB);
    cpu.set_pc(0xE123);

    // Echo RAM mirrors WRAM.
    assert_eq!(cpu.fetch().unwrap(), 0xAB);
    assert_eq!(cpu.pc, 0xE124);
}

#[test]
fn test_fetch_across_memory_regions() {
    let mut cpu = Cpu::default();

    cpu.bus.write_byte(0xDFFF, 0xAA);
    cpu.bus.write_byte(0xC000, 0xBB);

    cpu.set_pc(0xDFFF);

    assert_eq!(cpu.fetch().unwrap(), 0xAA);
    assert_eq!(cpu.pc, 0xE000);

    // E000 is the echo of C000.
    assert_eq!(cpu.fetch().unwrap(), 0xBB);
    assert_eq!(cpu.pc, 0xE001);
}

#[test]
fn test_fetch_hram_boundary() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xFFFE;

    cpu.bus.write_byte(0xFFFE, 0x42);
    cpu.bus.write_byte(0xFFFF, 0xA5);

    assert_eq!(cpu.fetch().unwrap(), 0x42);
    assert_eq!(cpu.pc, 0xFFFF);

    assert_eq!(cpu.fetch().unwrap(), 0xA5);
    assert_eq!(cpu.pc, 0x0000);
}

#[test]
fn test_step_ld_b_c() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC000;
    cpu.bus.write_byte(0xC000, 0x41); // LD B,C

    cpu.reg.set_reg(u3::new(2), 0x11); // B
    cpu.reg.set_reg(u3::new(3), 0x42); // C
    cpu.reg.set_reg(u3::new(1), 0xB0); // F

    assert!(cpu.step().is_ok());

    assert_eq!(cpu.reg.get_reg(u3::new(2)), 0x42);
    assert_eq!(cpu.reg.get_reg(u3::new(3)), 0x42);
    assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
    assert_eq!(cpu.pc, 0xC001);
}

#[test]
fn test_step_ld_b_hl() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC000;
    cpu.bus.write_byte(0xC000, 0x46); // LD B,(HL)

    cpu.reg.set_pair(u3::new(6), 0xC100);
    cpu.reg.set_reg(u3::new(1), 0xB0);
    cpu.bus.write_byte(0xC100, 0xAB);

    assert!(cpu.step().is_ok());

    assert_eq!(cpu.reg.get_reg(u3::new(2)), 0xAB);
    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC100);
    assert_eq!(cpu.bus.read_byte(0xC100), Some(0xAB));
    assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
    assert_eq!(cpu.pc, 0xC001);
}

#[test]
fn test_step_ld_hl_b() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC000;
    cpu.bus.write_byte(0xC000, 0x70); // LD (HL),B

    cpu.reg.set_pair(u3::new(6), 0xC100);
    cpu.reg.set_reg(u3::new(2), 0xAB);
    cpu.reg.set_reg(u3::new(1), 0xB0);
    cpu.bus.write_byte(0xC100, 0x22);

    assert!(cpu.step().is_ok());

    assert_eq!(cpu.bus.read_byte(0xC100), Some(0xAB));
    assert_eq!(cpu.reg.get_reg(u3::new(2)), 0xAB);
    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC100);
    assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
    assert_eq!(cpu.pc, 0xC001);
}

#[test]
fn test_step_ld_a_a() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC000;
    cpu.bus.write_byte(0xC000, 0x7F); // LD A,A

    cpu.reg.set_reg(u3::new(0), 0x55);
    cpu.reg.set_reg(u3::new(1), 0xB0);

    assert!(cpu.step().is_ok());

    assert_eq!(cpu.reg.get_reg(u3::new(0)), 0x55);
    assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
    assert_eq!(cpu.pc, 0xC001);
}

#[test]
fn test_step_halt_not_ld() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC000;
    cpu.bus.write_byte(0xC000, 0x76); // HALT

    // Use a valid HL memory address so an accidental
    // LD (HL),(HL) implementation would succeed.
    cpu.reg.set_pair(u3::new(6), 0xC100);
    cpu.bus.write_byte(0xC100, 0x42);

    cpu.step();
    assert!(cpu.halted.0);

    // It must not behave as LD (HL),(HL).
    assert_eq!(cpu.bus.read_byte(0xC100), Some(0x42));
    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC100);
    assert_eq!(cpu.pc, 0xC001);
}
#[test]
fn test_step_services_interrupt_without_decoding_vector() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC123;
    cpu.sp = 0xD000;
    cpu.ime.0 = true;

    assert_eq!(cpu.bus.write_byte(0xC123, 0x00), Some(())); // NOP; must not run.
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

    assert!(cpu.step().is_ok());

    // The interrupt service occupies this step; nothing at 0x0040 is decoded.
    assert_eq!(cpu.pc, 0x0040);
    assert_eq!(cpu.sp, 0xCFFE);
    assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x23));
    assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC1));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));
    assert!(!cpu.ime.0);
}

#[test]
fn test_step_halt_waits_without_pending_interrupts() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC000;
    cpu.sp = 0xD000;
    cpu.halted.0 = true;
    assert_eq!(cpu.bus.write_byte(0xC000, 0x00), Some(()));

    assert!(cpu.step().is_ok());

    assert!(cpu.halted.0);
    assert_eq!(cpu.pc, 0xC000);
    assert_eq!(cpu.sp, 0xD000);
}

#[test]
fn test_step_halt_wakes_with_ime_disabled() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC000;
    cpu.sp = 0xD000;
    cpu.halted.0 = true;
    cpu.ime.0 = false;
    assert_eq!(cpu.bus.write_byte(0xC000, 0x00), Some(())); // NOP
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0100), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0100), Some(()));

    assert!(cpu.step().is_ok());

    assert!(!cpu.halted.0);
    assert_eq!(cpu.pc, 0xC001); // Continues without servicing Timer.
    assert_eq!(cpu.sp, 0xD000);
    assert!(!cpu.ime.0);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b1110_0100));
}

#[test]
fn test_step_halt_services_interrupt_with_ime_enabled() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC000;
    cpu.sp = 0xD000;
    cpu.halted.0 = true;
    cpu.ime.0 = true;
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0100), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0100), Some(()));

    assert!(cpu.step().is_ok());

    assert_eq!(cpu.pc, 0x0050); // Timer vector
    assert_eq!(cpu.sp, 0xCFFE);
    assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x00));
    assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC0));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));
    assert!(!cpu.halted.0);
    assert!(!cpu.ime.0);
}

#[test]
fn test_step_ei_delay_with_interrupt_already_pending() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC000;
    cpu.sp = 0xD000;
    cpu.ime.0 = false;
    assert_eq!(cpu.bus.write_byte(0xC000, 0xFB), Some(())); // EI
    assert_eq!(cpu.bus.write_byte(0xC001, 0x00), Some(())); // NOP
    assert_eq!(cpu.bus.write_byte(0xC002, 0x00), Some(())); // NOP: must not execute on service step
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

    assert!(cpu.step().is_ok()); // EI: scheduling only
    assert_eq!(cpu.pc, 0xC001);
    assert!(!cpu.ime.0);
    assert!(cpu.ime.1);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE1));

    assert!(cpu.step().is_ok()); // NOP: completes EI delay
    assert_eq!(cpu.pc, 0xC002);
    assert!(cpu.ime.0);
    assert!(!cpu.ime.1);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE1));

    assert!(cpu.step().is_ok()); // Interrupt service, no NOP at 0xC002
    assert_eq!(cpu.pc, 0x0040);
    assert_eq!(cpu.sp, 0xCFFE);
    assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x02));
    assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC0));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));
    assert!(!cpu.ime.0);
}

#[test]
fn test_step_di_cancels_delayed_ei_with_pending_interrupt() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC000;
    cpu.sp = 0xD000;
    assert_eq!(cpu.bus.write_byte(0xC000, 0xFB), Some(())); // EI
    assert_eq!(cpu.bus.write_byte(0xC001, 0xF3), Some(())); // DI
    assert_eq!(cpu.bus.write_byte(0xC002, 0x00), Some(())); // NOP
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

    assert!(cpu.step().is_ok()); // EI
    assert!(!cpu.ime.0);
    assert!(cpu.ime.1);

    assert!(cpu.step().is_ok()); // DI
    assert_eq!(cpu.pc, 0xC002);
    assert!(!cpu.ime.0);
    assert!(!cpu.ime.1);

    assert!(cpu.step().is_ok()); // NOP, no interrupt service
    assert_eq!(cpu.pc, 0xC003);
    assert_eq!(cpu.sp, 0xD000);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE1));
}

#[test]
fn test_step_services_interrupt_with_ignored_stack_write() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC123;
    cpu.sp = 0xFEA1; // First push write targets unusable memory at 0xFEA0.
    cpu.ime.0 = true;
    assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0000_0001), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0000_0001), Some(()));

    assert_eq!(cpu.step().unwrap(), 20);
    assert_eq!(cpu.pc, 0x0040);
    assert_eq!(cpu.sp, 0xFE9F);
    assert_eq!(cpu.bus.read_byte(0xFE9F), Some(0x23));
    assert!(!cpu.ime.0);
}

#[test]
fn test_step_halt_instruction_stops_following_fetch() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xC000;
    assert_eq!(cpu.bus.write_byte(0xC000, 0x76), Some(())); // HALT
    assert_eq!(cpu.bus.write_byte(0xC001, 0x00), Some(())); // NOP

    assert!(cpu.step().is_ok());
    assert_eq!(cpu.pc, 0xC001);
    assert!(cpu.halted.0);

    assert!(cpu.step().is_ok());
    assert_eq!(cpu.pc, 0xC001);
    assert!(cpu.halted.0);
}

fn halted_cpu() -> Cpu {
    let mut cpu = Cpu::default();

    cpu.halted.0 = true;
    cpu.bus.iereg = 0;
    cpu.bus.ifreg = 0;

    cpu
}

#[test]
fn test_cpu_step_advances_ppu_by_four_t_cycles() {
    let mut cpu = halted_cpu();
    cpu.bus.ppu.lcdc.0 = 0x80;

    assert_eq!(cpu.bus.ppu.t, 0);

    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.bus.ppu.t, 4);
    assert_eq!(cpu.bus.ppu.ly, 0);
    assert_eq!(cpu.bus.ppu.stat & 0x03, 2);

    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.bus.ppu.t, 8);
}

#[test]
fn test_cpu_steps_advance_ppu_through_all_visible_modes() {
    let mut cpu = halted_cpu();
    cpu.bus.ppu.lcdc.0 = 0x80;

    // 21 steps * 4 cycles = 84 dots.
    for _ in 0..21 {
        cpu.step().unwrap();
    }

    assert_eq!(cpu.bus.ppu.t, 84);
    assert_eq!(cpu.bus.ppu.ly, 0);
    assert_eq!(cpu.bus.ppu.stat & 0x03, 3);

    // 43 steps * 4 cycles = 172 additional dots.
    for _ in 0..43 {
        cpu.step().unwrap();
    }

    assert_eq!(cpu.bus.ppu.t, 256);
    assert_eq!(cpu.bus.ppu.stat & 0x03, 0);

    // 50 steps * 4 cycles = 200 additional dots.
    for _ in 0..50 {
        cpu.step().unwrap();
    }

    assert_eq!(cpu.bus.ppu.t, 0);
    assert_eq!(cpu.bus.ppu.ly, 1);
    assert_eq!(cpu.bus.ppu.stat & 0x03, 0);

    // LY no longer matches the default LYC value of zero.
    assert_eq!(cpu.bus.ppu.stat & 0x04, 0);
}

#[test]
fn test_cpu_steps_advance_ppu_into_vblank() {
    let mut cpu = halted_cpu();
    cpu.bus.ppu.lcdc.0 = 0x80;

    // 144 scanlines * 456 cycles / 4 cycles per step.
    for _ in 0..16_416 {
        cpu.step().unwrap();
    }

    assert_eq!(cpu.bus.ppu.ly, 144);
    assert_eq!(cpu.bus.ppu.t, 0);
    assert_eq!(cpu.bus.ppu.stat & 0x03, 1);

    // The following scanline must remain in VBlank.
    for _ in 0..114 {
        cpu.step().unwrap();
    }

    assert_eq!(cpu.bus.ppu.ly, 145);
    assert_eq!(cpu.bus.ppu.t, 0);
    assert_eq!(cpu.bus.ppu.stat & 0x03, 1);
}

#[test]
fn test_cpu_steps_complete_ppu_frame() {
    let mut cpu = halted_cpu();
    cpu.bus.ppu.lcdc.0 = 0x80;

    // 154 scanlines * 456 cycles / 4 cycles per step.
    for _ in 0..17_556 {
        cpu.step().unwrap();
    }

    assert_eq!(cpu.bus.ppu.ly, 0);
    assert_eq!(cpu.bus.ppu.t, 0);
    assert_eq!(cpu.bus.ppu.stat & 0x03, 0);
    assert_eq!(cpu.bus.ppu.stat & 0x04, 0x04);
}

#[test]
fn test_cpu_step_respects_lcd_disable_and_updates_timer() {
    let mut cpu = halted_cpu();

    let initial_div = cpu.bus.timer.div;

    // LCD is disabled by default.
    assert_eq!(cpu.bus.ppu.lcdc.0 & 0x80, 0);

    cpu.step().unwrap();

    assert_eq!(cpu.bus.ppu.t, 0);
    assert_eq!(cpu.bus.timer.div.wrapping_sub(initial_div), 4);

    // Enable the LCD and advance both components.
    cpu.bus.ppu.lcdc.0 = 0x80;

    cpu.step().unwrap();

    assert_eq!(cpu.bus.ppu.t, 4);
    assert_eq!(cpu.bus.timer.div.wrapping_sub(initial_div), 8);

    // Disable the LCD again.
    cpu.bus.ppu.lcdc.0 = 0x00;

    cpu.step().unwrap();

    assert_eq!(cpu.bus.ppu.t, 4);
    assert_eq!(cpu.bus.timer.div.wrapping_sub(initial_div), 12);
}

fn halt_bug_cpu(program: &[u8], ie: u8, ifreg: u8) -> Cpu {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC000;
    cpu.sp = 0xD000;
    cpu.ime.0 = false;

    for (offset, &byte) in program.iter().enumerate() {
        assert_eq!(cpu.bus.write_byte(0xC000 + offset as u16, byte), Some(()));
    }

    assert_eq!(cpu.bus.write_byte(0xFFFF, ie), Some(()));
    assert_eq!(cpu.bus.write_byte(0xFF0F, ifreg), Some(()));

    cpu
}

#[test]
fn test_halt_bug_activation() {
    let mut cpu = halt_bug_cpu(&[0x76, 0x00], 0x01, 0x01);

    assert_eq!(cpu.step().unwrap(), 4);

    assert!(!cpu.halted.0);
    assert!(cpu.halted.1);
    assert_eq!(cpu.pc, 0xC001);
    assert_eq!(cpu.sp, 0xD000);
    assert!(!cpu.ime.0);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE1));
}

#[test]
fn test_halt_bug_repeats_single_byte_instruction() {
    // HALT; INC B; NOP
    let mut cpu = halt_bug_cpu(&[0x76, 0x04, 0x00], 0x01, 0x01);

    cpu.reg.set_reg(u3::new(2), 0x00);

    assert_eq!(cpu.step().unwrap(), 4);
    assert!(cpu.halted.1);

    // First INC B: PC does not advance.
    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.reg.get_reg(u3::new(2)), 0x01);
    assert_eq!(cpu.pc, 0xC001);
    assert!(!cpu.halted.1);

    // Second INC B: normal fetch.
    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.reg.get_reg(u3::new(2)), 0x02);
    assert_eq!(cpu.pc, 0xC002);

    // NOP
    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.pc, 0xC003);
    assert_eq!(cpu.reg.get_reg(u3::new(2)), 0x02);
}

#[test]
fn test_halt_bug_duplicates_opcode_as_immediate() {
    // HALT; LD A,0x42
    let mut cpu = halt_bug_cpu(&[0x76, 0x3E, 0x42], 0x01, 0x01);

    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.step().unwrap(), 8);

    // The opcode is read again as the immediate operand.
    assert_eq!(cpu.reg.get_reg(u3::new(0)), 0x3E);
    assert_eq!(cpu.pc, 0xC002);
    assert!(!cpu.halted.1);
}

#[test]
fn test_halt_bug_duplicates_cb_prefix() {
    // HALT; CB 00 (RLC B)
    let mut cpu = halt_bug_cpu(&[0x76, 0xCB, 0x00], 0x01, 0x01);

    cpu.reg.set_reg(u3::new(2), 0x00); // B
    cpu.reg.set_reg(u3::new(3), 0x00); // C
    cpu.reg.set_reg(u3::new(5), 0x00); // E

    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.step().unwrap(), 8);

    // CB CB is SET 1,E instead of RLC B.
    assert_eq!(cpu.reg.get_reg(u3::new(2)), 0x00);
    assert_eq!(cpu.reg.get_reg(u3::new(3)), 0x00);
    assert_eq!(cpu.reg.get_reg(u3::new(5)), 0x02);
    assert_eq!(cpu.pc, 0xC002);
    assert!(!cpu.halted.1);
}

#[test]
fn test_halt_bug_flag_consumed_only_once() {
    // HALT; NOP; NOP
    let mut cpu = halt_bug_cpu(&[0x76, 0x00, 0x00], 0x01, 0x01);

    assert_eq!(cpu.step().unwrap(), 4);
    assert!(cpu.halted.1);
    assert_eq!(cpu.pc, 0xC001);

    assert_eq!(cpu.step().unwrap(), 4);
    assert!(!cpu.halted.1);
    assert_eq!(cpu.pc, 0xC001);

    assert_eq!(cpu.step().unwrap(), 4);
    assert!(!cpu.halted.1);
    assert_eq!(cpu.pc, 0xC002);

    assert_eq!(cpu.step().unwrap(), 4);
    assert!(!cpu.halted.1);
    assert_eq!(cpu.pc, 0xC003);
}

#[test]
fn test_halt_without_pending_interrupt_does_not_trigger_bug() {
    for (ie, ifreg) in [(0x00, 0x00), (0x01, 0x00), (0x00, 0x01), (0x01, 0x02)] {
        let mut cpu = halt_bug_cpu(&[0x76, 0x00], ie, ifreg);

        assert_eq!(cpu.step().unwrap(), 4);
        assert!(cpu.halted.0);
        assert!(!cpu.halted.1);
        assert_eq!(cpu.pc, 0xC001);

        // CPU remains halted.
        assert_eq!(cpu.step().unwrap(), 4);
        assert!(cpu.halted.0);
        assert!(!cpu.halted.1);
        assert_eq!(cpu.pc, 0xC001);
    }
}

#[test]
fn test_halt_with_ime_enabled_does_not_trigger_bug() {
    let mut cpu = halt_bug_cpu(&[0x76, 0x00], 0x01, 0x00);

    cpu.ime.0 = true;

    assert_eq!(cpu.step().unwrap(), 4);
    assert!(cpu.halted.0);
    assert!(!cpu.halted.1);
    assert_eq!(cpu.pc, 0xC001);

    // Request VBlank after entering HALT.
    assert_eq!(cpu.bus.write_byte(0xFF0F, 0x01), Some(()));

    assert_eq!(cpu.step().unwrap(), 20);

    assert!(!cpu.halted.0);
    assert!(!cpu.halted.1);
    assert!(!cpu.ime.0);
    assert_eq!(cpu.pc, 0x0040);
    assert_eq!(cpu.sp, 0xCFFE);
    assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x01));
    assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC0));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));
}

#[test]
fn test_halt_bug_ignores_unused_interrupt_bits() {
    for (ie, ifreg) in [
        (0x20, 0x20),
        (0x40, 0x40),
        (0x80, 0x80),
        (0xE0, 0xE0),
        (0xE1, 0xE0),
    ] {
        let mut cpu = halt_bug_cpu(&[0x76, 0x00], ie, ifreg);

        assert_eq!(cpu.step().unwrap(), 4);

        assert!(cpu.halted.0);
        assert!(!cpu.halted.1);
        assert_eq!(cpu.pc, 0xC001);
    }
}

// DMG post-boot initialization (without executing the boot ROM).
fn post_boot_test_cartridge(checksum: u8) -> Cartridge {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("post_boot.gb");
    let mut rom = vec![0u8; 32768];
    // With all other header bytes zero, this makes the header checksum valid.
    rom[0x134] = 0u8.wrapping_sub(25).wrapping_sub(checksum);
    rom[0x14D] = checksum;
    rom[0x150] = 0xA5;
    std::fs::write(&path, rom).unwrap();
    Cartridge::load(path.to_str().unwrap()).unwrap()
}

#[test]
fn post_boot_cpu_zero_checksum() {
    let cpu = Cpu::post_boot_dmg(post_boot_test_cartridge(0));
    assert_eq!(cpu.reg.get_pair(u3::new(0)), 0x0180);
    assert!(cpu.reg.flags.z);
    assert!(!cpu.reg.flags.n);
    assert!(!cpu.reg.flags.h);
    assert!(!cpu.reg.flags.c);
}

#[test]
fn post_boot_cpu_nonzero_checksum() {
    for checksum in [1, 0x80, 0xFF] {
        let cpu = Cpu::post_boot_dmg(post_boot_test_cartridge(checksum));
        assert_eq!(cpu.reg.get_pair(u3::new(0)), 0x01B0);
        assert!(cpu.reg.flags.z);
        assert!(!cpu.reg.flags.n);
        assert!(cpu.reg.flags.h);
        assert!(cpu.reg.flags.c);
    }
}

#[test]
fn post_boot_cpu_state_and_cartridge() {
    let cpu = Cpu::post_boot_dmg(post_boot_test_cartridge(0x42));
    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x0013);
    assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x00D8);
    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x014D);
    assert_eq!(cpu.pc, 0x0100);
    assert_eq!(cpu.sp, 0xFFFE);
    assert_eq!(cpu.halted, (false, false));
    assert!(!cpu.stopped);
    assert!(!cpu.ime.0 && !cpu.ime.1);
    assert!(matches!(cpu.ime.2, IntAct::None));
    assert_eq!(cpu.t, (0, 0));
    assert_eq!(cpu.bus.read_byte(0x014D), Some(0x42));
    assert_eq!(cpu.bus.read_byte(0x0150), Some(0xA5));
}

#[test]
fn post_boot_div_first_transition() {
    let mut cpu = Cpu::post_boot_dmg(post_boot_test_cartridge(0));
    assert_eq!(cpu.bus.timer.div, 0xABC8);
    cpu.tick_components(55);
    assert_eq!(cpu.bus.read_byte(0xFF04), Some(0xAB));
    cpu.tick_components(1);
    assert_eq!(cpu.bus.timer.div, 0xAC00);
    assert_eq!(cpu.bus.read_byte(0xFF04), Some(0xAC));
    assert_eq!(cpu.bus.timer.tima, (0, None, false));
}

#[test]
fn post_boot_frontend_uses_core_initialization() {
    let cpu = Cpu::frontend_load(post_boot_test_cartridge(0));
    assert_eq!(cpu.frontend_pairs(), [0x0180, 0x0013, 0x00D8, 0x014D]);
    assert_eq!(cpu.frontend_pc(), 0x0100);
    assert_eq!(cpu.frontend_sp(), 0xFFFE);
    assert_eq!(cpu.frontend_status(), (false, false, false));
    assert_eq!(cpu.frontend_bus().read_byte(0xFF40), Some(0x91));
    assert_eq!(cpu.frontend_bus().read_byte(0xFF26), Some(0xF1));
    assert_eq!(cpu.frontend_bus().read_byte(0x0150), Some(0xA5));
}
