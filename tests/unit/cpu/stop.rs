use super::*;
use crate::bus::joy::Button;

fn setup_stop() -> Cpu {
    let mut cpu = Cpu::default();

    cpu.pc = 0xC000;
    cpu.sp = 0xFFFE;

    // STOP 0x00
    cpu.bus.write_byte(0xC000, 0x10).unwrap();
    cpu.bus.write_byte(0xC001, 0x00).unwrap();

    // NOP
    cpu.bus.write_byte(0xC002, 0x00).unwrap();
    cpu.bus.write_byte(0xC003, 0x00).unwrap();

    cpu.bus.write_byte(0xFF0F, 0x00).unwrap();
    cpu.bus.write_byte(0xFFFF, 0x00).unwrap();

    cpu
}

#[test]
fn test_stop_enters_stopped_state() {
    let mut cpu = setup_stop();

    assert!(!cpu.stopped);

    assert_eq!(cpu.step().unwrap(), 4);

    assert!(cpu.stopped);
    assert!(!cpu.halted.0);
}

#[test]
fn test_stop_advances_pc_two_bytes() {
    let mut cpu = setup_stop();

    cpu.step().unwrap();

    assert_eq!(cpu.pc, 0xC002);
}

#[test]
fn test_stop_resets_internal_divider() {
    let mut cpu = setup_stop();

    cpu.bus.timer.div = 0x1234;

    cpu.step().unwrap();

    assert!(cpu.stopped);
    assert_eq!(cpu.bus.timer.div, 0);
}

#[test]
fn test_stop_returns_zero_cycles() {
    let mut cpu = setup_stop();

    cpu.step().unwrap();

    for _ in 0..100 {
        assert_eq!(cpu.step().unwrap(), 0);
        assert!(cpu.stopped);
    }
}

#[test]
fn test_stop_preserves_program_counter() {
    let mut cpu = setup_stop();

    cpu.step().unwrap();

    let pc = cpu.pc;

    for _ in 0..100 {
        cpu.step().unwrap();
        assert_eq!(cpu.pc, pc);
    }
}

#[test]
fn test_stop_freezes_timer() {
    let mut cpu = setup_stop();

    cpu.bus.write_byte(0xFF05, 0x42).unwrap();
    cpu.bus.write_byte(0xFF07, 0x05).unwrap();

    cpu.step().unwrap();

    let div = cpu.bus.timer.div;
    let tima = cpu.bus.timer.tima;

    for _ in 0..1000 {
        assert_eq!(cpu.step().unwrap(), 0);
    }

    assert_eq!(cpu.bus.timer.div, div);
    assert_eq!(cpu.bus.timer.tima, tima);
}

#[test]
fn test_stop_freezes_ppu() {
    let mut cpu = setup_stop();

    cpu.bus.write_byte(0xFF40, 0x91).unwrap();

    cpu.step().unwrap();

    let ly = cpu.bus.ppu.ly;
    let stat = cpu.bus.ppu.stat;

    for _ in 0..1000 {
        assert_eq!(cpu.step().unwrap(), 0);
    }

    assert_eq!(cpu.bus.ppu.ly, ly);
    assert_eq!(cpu.bus.ppu.stat, stat);
}

#[test]
fn test_stop_unselected_button_does_not_wake_cpu() {
    let mut cpu = setup_stop();

    // Select directions only.
    cpu.bus.write_byte(0xFF00, 0x20).unwrap();

    cpu.step().unwrap();

    cpu.bus.press_button(Button::A);

    assert_eq!(cpu.step().unwrap(), 0);
    assert!(cpu.stopped);
    assert_eq!(cpu.pc, 0xC002);
}

#[test]
fn test_stop_no_selected_groups_does_not_wake_cpu() {
    let mut cpu = setup_stop();

    cpu.bus.write_byte(0xFF00, 0x30).unwrap();

    cpu.step().unwrap();

    cpu.bus.press_button(Button::Right);
    cpu.bus.press_button(Button::A);

    assert_eq!(cpu.step().unwrap(), 0);
    assert!(cpu.stopped);
}

#[test]
fn test_stop_selected_action_button_wakes_cpu() {
    let mut cpu = setup_stop();

    cpu.bus.write_byte(0xFF00, 0x10).unwrap();

    cpu.step().unwrap();

    assert!(cpu.stopped);

    cpu.bus.press_button(Button::A);

    assert_eq!(cpu.step().unwrap(), 4);

    assert!(!cpu.stopped);
    assert_eq!(cpu.pc, 0xC003);
}

#[test]
fn test_stop_selected_direction_button_wakes_cpu() {
    let mut cpu = setup_stop();

    cpu.bus.write_byte(0xFF00, 0x20).unwrap();

    cpu.step().unwrap();

    cpu.bus.press_button(Button::Right);

    assert_eq!(cpu.step().unwrap(), 4);

    assert!(!cpu.stopped);
    assert_eq!(cpu.pc, 0xC003);
}

#[test]
fn test_stop_wake_independent_of_ie_and_ime() {
    let mut cpu = setup_stop();

    cpu.ime.0 = false;

    cpu.bus.write_byte(0xFFFF, 0x00).unwrap();
    cpu.bus.write_byte(0xFF00, 0x10).unwrap();

    cpu.step().unwrap();

    cpu.bus.press_button(Button::Start);

    assert_eq!(cpu.step().unwrap(), 4);

    assert!(!cpu.stopped);
    assert!(!cpu.ime.0);
    assert_eq!(cpu.pc, 0xC003);

    // Joypad interrupt remains pending.
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xF0));
}

#[test]
fn test_stop_services_joypad_interrupt_on_wake() {
    let mut cpu = setup_stop();

    cpu.ime.0 = true;

    cpu.bus.write_byte(0xFFFF, 0x10).unwrap();
    cpu.bus.write_byte(0xFF00, 0x10).unwrap();

    cpu.step().unwrap();

    assert!(cpu.stopped);
    assert_eq!(cpu.pc, 0xC002);

    cpu.bus.press_button(Button::A);

    assert_eq!(cpu.step().unwrap(), 20);

    assert!(!cpu.stopped);
    assert!(!cpu.ime.0);

    // Joypad interrupt vector.
    assert_eq!(cpu.pc, 0x0060);

    // Return address pushed onto the stack.
    assert_eq!(cpu.sp, 0xFFFC);
    assert_eq!(cpu.bus.read_byte(0xFFFC), Some(0x02));
    assert_eq!(cpu.bus.read_byte(0xFFFD), Some(0xC0));

    // Interrupt acknowledged.
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));
}

#[test]
fn test_stop_resumes_timer_after_wake() {
    let mut cpu = setup_stop();

    cpu.bus.write_byte(0xFF00, 0x10).unwrap();

    cpu.step().unwrap();

    assert_eq!(cpu.bus.timer.div, 0);

    for _ in 0..100 {
        cpu.step().unwrap();
    }

    assert_eq!(cpu.bus.timer.div, 0);

    cpu.bus.press_button(Button::A);

    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.bus.timer.div, 4);

    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.bus.timer.div, 8);
}

#[test]
fn test_stop_div_reset_causes_tima_falling_edge() {
    let mut cpu = setup_stop();

    // Enable timer using DIV bit 3.
    cpu.bus.write_byte(0xFF07, 0x05).unwrap();
    cpu.bus.write_byte(0xFF05, 0x20).unwrap();

    cpu.bus.timer.div = 8;

    cpu.step().unwrap();

    // DIV advances from 8 to 12 during STOP fetch.
    // Resetting DIV then produces a falling edge.

    assert!(cpu.stopped);
    assert_eq!(cpu.bus.timer.div, 0);
    assert_eq!(cpu.bus.timer.tima.0, 0x21);
}
