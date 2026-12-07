use super::*;

fn read_timer(cpu: &Cpu, addr: u16) -> u8 {
    cpu.bus.read_byte(addr).unwrap()
}

fn write_timer(cpu: &mut Cpu, addr: u16, val: u8) {
    cpu.bus.write_byte(addr, val).unwrap();
}

#[test]
fn test_timer_tac_write_respects_instruction_timing() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xFF80;

    // LD A, 0x05
    cpu.bus.write_byte(0xFF80, 0x3E).unwrap();
    cpu.bus.write_byte(0xFF81, 0x05).unwrap();

    // LDH (0x07), A
    cpu.bus.write_byte(0xFF82, 0xE0).unwrap();
    cpu.bus.write_byte(0xFF83, 0x07).unwrap();

    assert_eq!(cpu.step().unwrap(), 8);
    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0));

    assert_eq!(cpu.step().unwrap(), 12);
    assert_eq!(cpu.bus.read_byte(0xFF07), Some(0xFD));

    // TAC was disabled during the earlier cycles of LDH.
    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0));
}

#[test]
fn test_div_register_read() {
    let mut cpu = Cpu::default();

    assert_eq!(read_timer(&cpu, 0xFF04), 0x00);

    cpu.tick(255);
    assert_eq!(read_timer(&cpu, 0xFF04), 0x00);

    cpu.tick(1);
    assert_eq!(read_timer(&cpu, 0xFF04), 0x01);
}

#[test]
fn test_div_register_write_resets_counter() {
    let mut cpu = Cpu::default();

    cpu.tick(128);
    cpu.tick(128);

    assert_eq!(read_timer(&cpu, 0xFF04), 0x01);

    write_timer(&mut cpu, 0xFF04, 0xAB);

    assert_eq!(read_timer(&cpu, 0xFF04), 0x00);
    assert_eq!(cpu.bus.timer.div, 0x0000);
}

#[test]
fn test_tima_register_read_write() {
    let mut cpu = Cpu::default();

    assert_eq!(read_timer(&cpu, 0xFF05), 0x00);

    write_timer(&mut cpu, 0xFF05, 0x42);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x42);
}

#[test]
fn test_tma_register_read_write() {
    let mut cpu = Cpu::default();

    assert_eq!(read_timer(&cpu, 0xFF06), 0x00);

    write_timer(&mut cpu, 0xFF06, 0x9A);

    assert_eq!(read_timer(&cpu, 0xFF06), 0x9A);
}

#[test]
fn test_tac_register_read_write() {
    let mut cpu = Cpu::default();

    assert_eq!(read_timer(&cpu, 0xFF07), 0xF8);

    write_timer(&mut cpu, 0xFF07, 0xFF);

    assert_eq!(cpu.bus.timer.tac, 0x07);
    assert_eq!(read_timer(&cpu, 0xFF07), 0xFF);

    write_timer(&mut cpu, 0xFF07, 0x00);

    assert_eq!(cpu.bus.timer.tac, 0x00);
    assert_eq!(read_timer(&cpu, 0xFF07), 0xF8);
}

#[test]
fn test_timer_disabled() {
    let mut cpu = Cpu::default();

    write_timer(&mut cpu, 0xFF05, 0x10);

    cpu.tick(255);
    cpu.tick(255);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x10);
    assert_eq!(read_timer(&cpu, 0xFF04), 0x01);
}

#[test]
fn test_timer_all_frequencies() {
    let cases: [(u8, u16); 4] = [(0b00, 1024), (0b01, 16), (0b10, 64), (0b11, 256)];

    for (frequency, period) in cases {
        let mut cpu = Cpu::default();

        write_timer(&mut cpu, 0xFF07, 0x04 | frequency);

        for _ in 0..(period - 1) {
            cpu.tick(1);
        }

        assert_eq!(
            read_timer(&cpu, 0xFF05),
            0,
            "TIMA incremented too early for frequency {frequency:02b}"
        );

        cpu.tick(1);

        assert_eq!(
            read_timer(&cpu, 0xFF05),
            1,
            "Incorrect TIMA frequency {frequency:02b}"
        );

        for _ in 0..period {
            cpu.tick(1);
        }

        assert_eq!(read_timer(&cpu, 0xFF05), 2);
    }
}

#[test]
fn test_timer_multiple_falling_edges() {
    let mut cpu = Cpu::default();

    write_timer(&mut cpu, 0xFF07, 0x05);

    cpu.tick(32);
    assert_eq!(read_timer(&cpu, 0xFF05), 2);

    cpu.tick(48);
    assert_eq!(read_timer(&cpu, 0xFF05), 5);
}

#[test]
fn test_div_write_triggers_falling_edge() {
    let mut cpu = Cpu::default();

    write_timer(&mut cpu, 0xFF07, 0x05);

    cpu.tick(8);
    assert_eq!(read_timer(&cpu, 0xFF05), 0);

    // Resetting DIV while the selected bit is high
    // generates a falling edge.
    write_timer(&mut cpu, 0xFF04, 0xAB);

    assert_eq!(read_timer(&cpu, 0xFF04), 0);
    assert_eq!(read_timer(&cpu, 0xFF05), 1);

    // Resetting DIV again must not generate another edge.
    write_timer(&mut cpu, 0xFF04, 0x00);

    assert_eq!(read_timer(&cpu, 0xFF05), 1);
}

#[test]
fn test_tac_write_triggers_falling_edge() {
    let mut cpu = Cpu::default();

    cpu.tick(8);

    // Enable the timer with divider bit 3 selected.
    write_timer(&mut cpu, 0xFF07, 0x05);

    assert_eq!(read_timer(&cpu, 0xFF05), 0);

    // Disabling the timer generates a falling edge.
    write_timer(&mut cpu, 0xFF07, 0x00);

    assert_eq!(read_timer(&cpu, 0xFF05), 1);

    // Disabling it again must not generate another edge.
    write_timer(&mut cpu, 0xFF07, 0x00);

    assert_eq!(read_timer(&cpu, 0xFF05), 1);

    // Switching from a high selected bit to a low one
    // also generates a falling edge.
    write_timer(&mut cpu, 0xFF07, 0x05);
    write_timer(&mut cpu, 0xFF07, 0x06);

    assert_eq!(read_timer(&cpu, 0xFF05), 2);
}

#[test]
fn test_tima_overflow_reload_and_interrupt() {
    let mut cpu = Cpu::default();

    write_timer(&mut cpu, 0xFF05, 0xFF);
    write_timer(&mut cpu, 0xFF06, 0x42);
    write_timer(&mut cpu, 0xFF07, 0x05);

    // Preserve an existing VBlank interrupt request.
    cpu.bus.write_byte(0xFF0F, 0x01);

    cpu.tick(16);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x00);
    assert_eq!(cpu.bus.timer.tima.1, Some(4));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE1));

    cpu.tick(3);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x00);
    assert_eq!(cpu.bus.timer.tima.1, Some(1));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE1));

    // Reload TIMA and request the interrupt on cycle four.
    cpu.tick(1);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x42);
    assert_eq!(cpu.bus.timer.tima.1, None);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE5));

    // The interrupt request must not repeat automatically.
    cpu.bus.write_byte(0xFF0F, 0x00);

    cpu.tick(1);

    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));
}

#[test]
fn test_tima_write_cancels_pending_reload() {
    let mut cpu = Cpu::default();

    write_timer(&mut cpu, 0xFF05, 0xFF);
    write_timer(&mut cpu, 0xFF06, 0x80);
    write_timer(&mut cpu, 0xFF07, 0x05);

    cpu.tick(16);

    assert_eq!(cpu.bus.timer.tima.1, Some(4));

    cpu.tick(2);

    assert_eq!(cpu.bus.timer.tima.1, Some(2));

    // Writing TIMA cancels the pending reload.
    write_timer(&mut cpu, 0xFF05, 0x33);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x33);
    assert_eq!(cpu.bus.timer.tima.1, None);

    cpu.tick(2);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x33);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));

    // Normal timer increments resume.
    cpu.tick(12);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x34);
}

#[test]
fn test_tma_write_during_pending_reload() {
    let mut cpu = Cpu::default();

    write_timer(&mut cpu, 0xFF05, 0xFF);
    write_timer(&mut cpu, 0xFF06, 0x42);
    write_timer(&mut cpu, 0xFF07, 0x05);

    cpu.tick(16);
    cpu.tick(2);

    // The pending reload must use the latest TMA value.
    write_timer(&mut cpu, 0xFF06, 0x99);

    cpu.tick(2);

    assert_eq!(read_timer(&cpu, 0xFF05), 0x99);
    assert_eq!(cpu.bus.timer.tima.1, None);
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE4));
}

#[test]
fn test_tima_write_ignored_during_reload() {
    let mut cpu = Cpu::default();

    cpu.bus.write_byte(0xFF05, 0xFF).unwrap();
    cpu.bus.write_byte(0xFF06, 0x42).unwrap();
    cpu.bus.write_byte(0xFF07, 0x05).unwrap();

    // Trigger TIMA overflow.
    cpu.tick(16);

    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x00));
    assert_eq!(cpu.bus.timer.tima.1, Some(4));
    assert!(!cpu.bus.timer.tima.2);

    // Complete the four-cycle reload delay.
    cpu.tick(4);

    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x42));
    assert_eq!(cpu.bus.timer.tima.1, None);
    assert!(cpu.bus.timer.tima.2);

    // A TIMA write during the reload cycle must be ignored.
    cpu.bus.write_byte(0xFF05, 0x99).unwrap();

    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x42));
    assert!(cpu.bus.timer.tima.2);

    // The next T-cycle ends the reload state.
    cpu.tick(1);

    assert!(!cpu.bus.timer.tima.2);

    // TIMA writes must work normally again.
    cpu.bus.write_byte(0xFF05, 0x99).unwrap();

    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x99));
}

#[test]
fn test_tma_write_updates_tima_during_reload() {
    let mut cpu = Cpu::default();

    cpu.bus.write_byte(0xFF05, 0xFF).unwrap();
    cpu.bus.write_byte(0xFF06, 0x42).unwrap();
    cpu.bus.write_byte(0xFF07, 0x05).unwrap();

    // Trigger overflow and complete the reload delay.
    cpu.tick(16);
    cpu.tick(4);

    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x42));
    assert!(cpu.bus.timer.tima.2);

    // Writing TMA during reload must update both registers.
    cpu.bus.write_byte(0xFF06, 0x99).unwrap();

    assert_eq!(cpu.bus.read_byte(0xFF06), Some(0x99));
    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x99));

    // The write must not change the reload state.
    assert_eq!(cpu.bus.timer.tima.1, None);
    assert!(cpu.bus.timer.tima.2);

    // Outside the reload state, writing TMA must not modify TIMA.
    cpu.tick(1);

    assert!(!cpu.bus.timer.tima.2);

    cpu.bus.write_byte(0xFF06, 0x55).unwrap();

    assert_eq!(cpu.bus.read_byte(0xFF06), Some(0x55));
    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x99));
}

#[test]
fn test_cpu_tima_write_ignored_on_reload_cycle() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xFF80;

    // LD A, 0x99
    cpu.bus.write_byte(0xFF80, 0x3E).unwrap();
    cpu.bus.write_byte(0xFF81, 0x99).unwrap();

    // LDH (0x05), A
    cpu.bus.write_byte(0xFF82, 0xE0).unwrap();
    cpu.bus.write_byte(0xFF83, 0x05).unwrap();

    cpu.bus.write_byte(0xFF05, 0xFF).unwrap();
    cpu.bus.write_byte(0xFF06, 0x42).unwrap();
    cpu.bus.write_byte(0xFF07, 0x05).unwrap();

    assert_eq!(cpu.step().unwrap(), 8);
    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0xFF));

    // Overflow occurs at T=16, reload at T=20.
    // The CPU writes TIMA at T=20.
    assert_eq!(cpu.step().unwrap(), 12);

    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x42));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE4));
}

#[test]
fn test_cpu_tima_write_accepted_after_reload_cycle() {
    let mut cpu = Cpu::default();
    cpu.pc = 0xFF80;

    // LD A, 0x99
    cpu.bus.write_byte(0xFF80, 0x3E).unwrap();
    cpu.bus.write_byte(0xFF81, 0x99).unwrap();

    // NOP
    cpu.bus.write_byte(0xFF82, 0x00).unwrap();

    // LDH (0x05), A
    cpu.bus.write_byte(0xFF83, 0xE0).unwrap();
    cpu.bus.write_byte(0xFF84, 0x05).unwrap();

    cpu.bus.write_byte(0xFF05, 0xFF).unwrap();
    cpu.bus.write_byte(0xFF06, 0x42).unwrap();
    cpu.bus.write_byte(0xFF07, 0x05).unwrap();

    // T=8
    assert_eq!(cpu.step().unwrap(), 8);

    // T=12
    assert_eq!(cpu.step().unwrap(), 4);

    // Overflow at T=16.
    // Reload at T=20.
    // TIMA write at T=24, after the reload cycle.
    assert_eq!(cpu.step().unwrap(), 12);

    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x99));
    assert_eq!(cpu.bus.read_byte(0xFF06), Some(0x42));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE4));
    assert!(!cpu.bus.timer.tima.2);
}

#[test]
fn test_timer_interrupt_is_serviced_by_cpu() {
    let mut cpu = Cpu::default();

    cpu.pc = 0xFF80;
    cpu.sp = 0xFFFE;
    cpu.ime.0 = true;

    // Fill HRAM with four NOPs followed by INC B.
    for addr in 0xFF80..0xFF84 {
        cpu.bus.write_byte(addr, 0x00).unwrap();
    }

    cpu.bus.write_byte(0xFF84, 0x04).unwrap();
    let bc_before = cpu.reg.get_pair(ux::u3::new(2));

    // Enable the Timer interrupt.
    cpu.bus.write_byte(0xFFFF, 0x04).unwrap();
    cpu.bus.write_byte(0xFF0F, 0x00).unwrap();

    // Configure TIMA to overflow after 16 T-cycles.
    cpu.bus.write_byte(0xFF05, 0xFF).unwrap();
    cpu.bus.write_byte(0xFF06, 0x42).unwrap();
    cpu.bus.write_byte(0xFF07, 0x05).unwrap();

    // Execute four NOPs: 16 T-cycles.
    for _ in 0..4 {
        assert_eq!(cpu.step().unwrap(), 4);
    }

    // Overflow occurred, but reload is still pending.
    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x00));
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));

    // The next opcode fetch completes the reload and accepts the IRQ.
    assert_eq!(cpu.pc, 0xFF84);
    assert_eq!(cpu.step().unwrap(), 20);

    // TIMA continues ticking during interrupt service.
    assert_eq!(cpu.bus.read_byte(0xFF05), Some(0x43));
    assert_eq!(cpu.bus.timer.div, 36);

    // INC B must not execute.
    assert_eq!(cpu.reg.get_pair(ux::u3::new(2)), bc_before);

    // Timer interrupt vector.
    assert_eq!(cpu.pc, 0x0050);

    // The return address was pushed onto the stack.
    assert_eq!(cpu.sp, 0xFFFC);
    assert_eq!(cpu.bus.read_byte(0xFFFC), Some(0x84));
    assert_eq!(cpu.bus.read_byte(0xFFFD), Some(0xFF));

    // The interrupt request was acknowledged.
    assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0xE0));

    // IME is disabled while servicing the interrupt.
    assert!(!cpu.ime.0);
}
