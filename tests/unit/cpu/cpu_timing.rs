use ux::u3;

use super::*;

const START: u16 = 0xC000;
const STACK: u16 = 0xC200;

fn execute(program: &[u8], prepare: impl FnOnce(&mut Cpu)) -> (Cpu, u8) {
    let mut cpu = Cpu::default();
    cpu.pc = START;
    for (i, byte) in program.iter().enumerate() {
        assert_eq!(cpu.bus.write_byte(START + i as u16, *byte), Some(()));
    }
    prepare(&mut cpu);
    let cycles = cpu.step().expect("instruction should execute");
    assert_eq!(cpu.t.0, cycles, "cpu.t.0 must match step()");
    (cpu, cycles)
}

#[test]
fn basic_instructions() {
    let cases: &[(&[u8], u8)] = &[
        (&[0x00], 4),              // NOP
        (&[0x06, 0x42], 8),        // LD B,d8
        (&[0x01, 0x34, 0x12], 12), // LD BC,d16
        (&[0x03], 8),              // INC BC
        (&[0x0B], 8),              // DEC BC
        (&[0x09], 8),              // ADD HL,BC
        (&[0x80], 4),              // ADD A,B
        (&[0xCB, 0x00], 8),        // RLC B
        (&[0xE9], 4),              // JP HL
        (&[0xF9], 8),              // LD SP,HL
        (&[0xE8, 0x01], 16),       // ADD SP,+1
        (&[0xF8, 0x01], 12),       // LD HL,SP+1
        (&[0xC3, 0x40, 0xC1], 16), // JP a16
        (&[0x18, 0x02], 12),       // JR +2
    ];
    for &(bytes, expected) in cases {
        let (_, cycles) = execute(bytes, |_| {});
        assert_eq!(cycles, expected, "opcode 0x{:02X}", bytes[0]);
    }
}

#[test]
fn hl_memory_and_cb_instructions() {
    let cases: &[(&[u8], u8)] = &[
        (&[0x46], 8),        // LD B,(HL)
        (&[0x34], 12),       // INC (HL)
        (&[0xCB, 0x06], 16), // RLC (HL)
        (&[0xCB, 0x46], 12), // BIT 0,(HL)
        (&[0xCB, 0xC6], 16), // SET 0,(HL)
    ];
    for &(bytes, expected) in cases {
        let (_, cycles) = execute(bytes, |cpu| {
            cpu.reg.set_pair(u3::new(6), 0xC100); // HL
            cpu.bus.write_byte(0xC100, 0x81);
        });
        assert_eq!(cycles, expected, "opcode {:X?}", bytes);
    }
}

#[test]
fn push_and_pop() {
    let (cpu, cycles) = execute(&[0xC5], |cpu| {
        // PUSH BC
        cpu.sp = STACK;
        cpu.reg.set_pair(u3::new(2), 0x1234);
    });
    assert_eq!(cycles, 16);
    assert_eq!(cpu.sp, STACK - 2);
    assert_eq!(cpu.bus.read_byte(STACK - 2), Some(0x34));
    assert_eq!(cpu.bus.read_byte(STACK - 1), Some(0x12));

    let (cpu, cycles) = execute(&[0xC1], |cpu| {
        // POP BC
        cpu.sp = STACK - 2;
        cpu.bus.write_byte(STACK - 2, 0x34);
        cpu.bus.write_byte(STACK - 1, 0x12);
    });
    assert_eq!(cycles, 12);
    assert_eq!(cpu.sp, STACK);
    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
}

#[test]
fn ret_and_reti() {
    for opcode in [0xC9, 0xD9] {
        // RET, RETI
        let (cpu, cycles) = execute(&[opcode], |cpu| {
            cpu.sp = STACK;
            cpu.bus.write_byte(STACK, 0x40);
            cpu.bus.write_byte(STACK + 1, 0xC1);
        });
        assert_eq!(cycles, 16);
        assert_eq!(cpu.pc, 0xC140);
        assert_eq!(cpu.sp, STACK + 2);
        if opcode == 0xD9 {
            assert!(cpu.ime.0, "RETI must enable IME");
        }
    }
}

#[test]
fn call_and_rst() {
    let (cpu, cycles) = execute(&[0xCD, 0x40, 0xC1], |cpu| cpu.sp = STACK);
    assert_eq!(cycles, 24);
    assert_eq!(cpu.pc, 0xC140);
    assert_eq!(cpu.sp, STACK - 2);
    assert_eq!(cpu.bus.read_byte(STACK - 2), Some(0x03));
    assert_eq!(cpu.bus.read_byte(STACK - 1), Some(0xC0));

    let (cpu, cycles) = execute(&[0xC7], |cpu| cpu.sp = STACK); // RST 00h
    assert_eq!(cycles, 16);
    assert_eq!(cpu.pc, 0x0000);
    assert_eq!(cpu.sp, STACK - 2);
}

#[test]
fn conditional_jr_taken_and_not_taken() {
    for (z, expected, pc) in [(true, 8, 0xC002), (false, 12, 0xC004)] {
        let (cpu, cycles) = execute(&[0x20, 0x02], |cpu| cpu.reg.flags.z = z); // JR NZ,+2
        assert_eq!(cycles, expected);
        assert_eq!(cpu.pc, pc);
    }
}

#[test]
fn conditional_jp_taken_and_not_taken() {
    for (z, expected, pc) in [(true, 12, 0xC003), (false, 16, 0xC140)] {
        let (cpu, cycles) = execute(&[0xC2, 0x40, 0xC1], |cpu| cpu.reg.flags.z = z); // JP NZ,a16
        assert_eq!(cycles, expected);
        assert_eq!(cpu.pc, pc);
    }
}

#[test]
fn conditional_call_taken_and_not_taken() {
    for (z, expected, pc, sp) in [(true, 12, 0xC003, STACK), (false, 24, 0xC140, STACK - 2)] {
        let (cpu, cycles) = execute(&[0xC4, 0x40, 0xC1], |cpu| {
            cpu.sp = STACK;
            cpu.reg.flags.z = z;
        }); // CALL NZ,a16
        assert_eq!(cycles, expected);
        assert_eq!(cpu.pc, pc);
        assert_eq!(cpu.sp, sp);
    }
}

#[test]
fn conditional_ret_taken_and_not_taken() {
    for (z, expected, pc, sp) in [(true, 8, 0xC001, STACK), (false, 20, 0xC140, STACK + 2)] {
        let (cpu, cycles) = execute(&[0xC0], |cpu| {
            // RET NZ
            cpu.sp = STACK;
            cpu.reg.flags.z = z;
            cpu.bus.write_byte(STACK, 0x40);
            cpu.bus.write_byte(STACK + 1, 0xC1);
        });
        assert_eq!(cycles, expected);
        assert_eq!(cpu.pc, pc);
        assert_eq!(cpu.sp, sp);
    }
}

#[test]
fn stop_uses_four_t_cycles_and_two_bytes() {
    let (cpu, cycles) = execute(&[0x10, 0x00], |_| {});
    assert_eq!(cycles, 4);
    assert_eq!(cpu.pc, START + 2);
    assert!(cpu.stopped);
}

#[test]
fn ld_a16_sp_uses_twenty_t_cycles() {
    let (cpu, cycles) = execute(&[0x08, 0x00, 0xC1], |cpu| cpu.sp = 0x1234);
    assert_eq!(cycles, 20);
    assert_eq!(cpu.bus.read_byte(0xC100), Some(0x34));
    assert_eq!(cpu.bus.read_byte(0xC101), Some(0x12));
}

#[test]
fn step_resets_cycle_counter() {
    let mut cpu = Cpu::default();
    cpu.pc = START;
    cpu.bus.write_byte(START, 0x00); // NOP
    cpu.bus.write_byte(START + 1, 0x06); // LD B,d8
    cpu.bus.write_byte(START + 2, 0x42);
    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.t.0, 4);
    assert_eq!(cpu.step().unwrap(), 8);
    assert_eq!(cpu.t.0, 8);
}

#[test]
fn interrupt_service_uses_twenty_t_cycles() {
    let mut cpu = Cpu::default();
    cpu.pc = START;
    cpu.sp = STACK;
    cpu.ime.0 = true;
    cpu.bus.write_byte(0xFFFF, 0x01); // IE: VBlank
    cpu.bus.write_byte(0xFF0F, 0x01); // IF: VBlank requested

    assert_eq!(cpu.step().unwrap(), 20);
    assert_eq!(cpu.t.0, 20);
    assert_eq!(cpu.pc, 0x0040);
    assert_eq!(cpu.sp, STACK - 2);
}

#[test]
fn halt_entry_and_idle_cycles() {
    let mut cpu = Cpu::default();
    cpu.pc = START;
    cpu.bus.write_byte(START, 0x76); // HALT
    assert_eq!(cpu.step().unwrap(), 4);
    assert!(cpu.halted.0);
    assert_eq!(cpu.step().unwrap(), 4);
    assert_eq!(cpu.t.0, 4);
    assert_eq!(cpu.pc, START + 1);
}
