use super::*;

#[test]
fn test_every_cb_opcode_and_flags() {
    let inputs = [
        0x00u8, 0x01, 0x02, 0x08, 0x10, 0x55, 0x7F, 0x80, 0x81, 0xAA, 0xFF,
    ];

    for opcode in 0u8..=0xFF {
        for input in inputs {
            for old_carry in [false, true] {
                let mut cpu = Cpu::default();
                cpu.pc = 0xC000;

                assert_eq!(cpu.bus.write_byte(0xC000, 0xCB), Some(()));
                assert_eq!(cpu.bus.write_byte(0xC001, opcode), Some(()));

                let operand = opcode & 0x07;
                let bit = (opcode >> 3) & 0x07;

                match operand {
                    0..=5 => cpu.reg.set_reg(u3::new(operand + 2), input),
                    6 => {
                        cpu.reg.set_pair(u3::new(6), 0xC100);
                        assert_eq!(cpu.bus.write_byte(0xC100, input), Some(()));
                    }
                    7 => cpu.reg.set_reg(u3::new(0), input),
                    _ => unreachable!(),
                }

                cpu.reg.flags.z = true;
                cpu.reg.flags.n = true;
                cpu.reg.flags.h = false;
                cpu.reg.flags.c = old_carry;
                cpu.reg.update_flag_reg();

                let original_f = cpu.reg.get_reg(u3::new(1));

                let (expected, expected_f): (u8, u8) = if opcode < 0x40 {
                    let (result, carry) = match opcode >> 3 {
                        0 => (input.rotate_left(1), input & 0x80 != 0),
                        1 => (input.rotate_right(1), input & 0x01 != 0),
                        2 => ((input << 1) | old_carry as u8, input & 0x80 != 0),
                        3 => ((input >> 1) | ((old_carry as u8) << 7), input & 0x01 != 0),
                        4 => (input << 1, input & 0x80 != 0),
                        5 => (((input as i8) >> 1) as u8, input & 0x01 != 0),
                        6 => (input.rotate_left(4), false),
                        7 => (input >> 1, input & 0x01 != 0),
                        _ => unreachable!(),
                    };

                    let flags =
                        (if result == 0 { 0x80 } else { 0 }) | (if carry { 0x10 } else { 0 });

                    (result, flags)
                } else if opcode < 0x80 {
                    let zero = (input & (1u8 << bit)) == 0;

                    let flags =
                        (if zero { 0x80 } else { 0 }) | 0x20 | (if old_carry { 0x10 } else { 0 });

                    (input, flags)
                } else if opcode < 0xC0 {
                    (input & !(1u8 << bit), original_f)
                } else {
                    (input | (1u8 << bit), original_f)
                };

                let context = format!(
                    "CB {:02X}, input {:02X}, carry {}",
                    opcode, input, old_carry
                );

                assert!(cpu.step().is_ok(), "{context}: execution failed");

                let actual = match operand {
                    0..=5 => cpu.reg.get_reg(u3::new(operand + 2)),
                    6 => cpu.bus.read_byte(0xC100).unwrap(),
                    7 => cpu.reg.get_reg(u3::new(0)),
                    _ => unreachable!(),
                };

                assert_eq!(actual, expected, "{context}: wrong result");
                assert_eq!(
                    cpu.reg.get_reg(u3::new(1)),
                    expected_f,
                    "{context}: wrong flags"
                );
                assert_eq!(cpu.pc, 0xC002, "{context}: wrong PC");
            }
        }
    }
}
