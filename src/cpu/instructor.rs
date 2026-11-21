use super::Cpu;
use std::io::{Error, ErrorKind};
use ux::*;

pub fn read_operand(cpu: &mut Cpu, opr: u3) -> Result<u8, Error> {
    if opr == u3::new(0b111) {
        Ok(cpu.reg.get_reg(u3::new(0)))
    } else if opr == u3::new(0b110) {
        Ok(cpu
            .bus
            .read_byte(cpu.reg.get_pair(opr))
            .ok_or(Error::new(ErrorKind::InvalidData, "could not read operand"))?)
    } else {
        Ok(cpu.reg.get_reg(opr + u3::new(2)))
    }
}

pub fn write_operand(cpu: &mut Cpu, opr: u3, val: u8) -> Result<(), Error> {
    if opr == u3::new(0b111) {
        cpu.reg.set_reg(u3::new(0), val)
    } else if opr == u3::new(0b110) {
        cpu.bus
            .write_byte(cpu.reg.get_pair(opr), val)
            .ok_or(Error::new(
                ErrorKind::InvalidData,
                "could not write operand",
            ))?
    } else {
        cpu.reg.set_reg(opr + u3::new(2), val)
    }
    Ok(())
}

pub trait Instructor {
    fn decode(&mut self) -> Result<(), Error>;
}

impl Instructor for Cpu {
    fn decode(&mut self) -> Result<(), Error> {
        let byte = self.fetch()?;
        match byte {
            0x00 => Ok(()),
            0x40..=0x7F => {
                if byte == 0x76 {
                    Err(Error::new(ErrorKind::Unsupported, "halt is not suported"))
                } else {
                    load_register(self, &byte)
                }
            }
            0x80..=0xBF => arithmetic_unit(self, &byte),
            _ => Err(Error::new(ErrorKind::InvalidData, "instruction not valid")),
        }
    }
}

fn load_register(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let val = read_operand(cpu, u3::new(byte & 0b000000111))?;
    write_operand(cpu, u3::new((byte & 0b000111000) >> 3), val)?;
    Ok(())
}

fn add(cpu: &mut Cpu, areg: u3, a: u8, src: u8, c: u8) -> Result<(), Error> {
    let res = a.wrapping_add(src.wrapping_add(c));
    cpu.reg.flags.z = res == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = (a & 0x0F) + (src & 0x0F) + c > 0xF;
    cpu.reg.flags.c = a as u16 + src as u16 + c as u16 > 0xFF;
    cpu.reg.update_flag_reg();
    write_operand(cpu, areg, res)?;
    Ok(())
}

fn sub(cpu: &mut Cpu, areg: u3, a: u8, src: u8, c: u8) -> Result<(), Error> {
    let res = a.wrapping_sub(src).wrapping_sub(c);
    cpu.reg.flags.z = res == 0;
    cpu.reg.flags.n = true;
    cpu.reg.flags.h = (a & 0x0F) < (src & 0x0F) + c;
    cpu.reg.flags.c = (a as u16) < (src as u16 + c as u16);
    cpu.reg.update_flag_reg();
    write_operand(cpu, areg, res)?;
    Ok(())
}

fn comp(cpu: &mut Cpu, a: u8, src: u8) {
    let res = a.wrapping_sub(src);
    cpu.reg.flags.z = res == 0;
    cpu.reg.flags.n = true;
    cpu.reg.flags.h = (a & 0x0F) < (src & 0x0F);
    cpu.reg.flags.c = a < src;
    cpu.reg.update_flag_reg();
}

fn and(cpu: &mut Cpu, areg: u3, a: u8, src: u8) -> Result<(), Error> {
    let res = a & src;
    cpu.reg.flags.z = res == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = true;
    cpu.reg.flags.c = false;
    cpu.reg.update_flag_reg();
    write_operand(cpu, areg, res)
}
fn xor(cpu: &mut Cpu, areg: u3, a: u8, src: u8) -> Result<(), Error> {
    let res = a ^ src;
    cpu.reg.flags.z = res == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.flags.c = false;
    cpu.reg.update_flag_reg();
    write_operand(cpu, areg, res)
}

fn or(cpu: &mut Cpu, areg: u3, a: u8, src: u8) -> Result<(), Error> {
    let res = a | src;
    cpu.reg.flags.z = res == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.flags.c = false;
    cpu.reg.update_flag_reg();
    write_operand(cpu, areg, res)
}

fn arithmetic_unit(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let (src, areg, a): (u8, u3, u8) = (
        read_operand(cpu, u3::new(byte & 0b000000111))?,
        u3::new(0b111),
        read_operand(cpu, u3::new(0b111))?,
    );
    let c = cpu.reg.flags.c as u8;
    match (*byte & 0b000111000) >> 3 {
        0b000 => add(cpu, areg, a, src, 0),
        0b001 => add(cpu, areg, a, src, c),
        0b010 => sub(cpu, areg, a, src, 0),
        0b011 => sub(cpu, areg, a, src, c),
        0b100 => and(cpu, areg, a, src),
        0b101 => xor(cpu, areg, a, src),
        0b110 => or(cpu, areg, a, src),
        0b111 => Ok(comp(cpu, a, src)),
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nop() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xC000, 0x00);
        cpu.pc = 0xC000;

        assert!(cpu.step().is_ok());
        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_invalid_opcode() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xC000, 0xD3);
        cpu.pc = 0xC000;

        assert_eq!(cpu.step().unwrap_err().kind(), ErrorKind::InvalidData);

        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_instruction_fetch_error() {
        let mut cpu = Cpu::default();

        cpu.pc = 0x8000;

        assert_eq!(cpu.step().unwrap_err().kind(), ErrorKind::UnexpectedEof);

        assert_eq!(cpu.pc, 0x8000);
    }

    #[test]
    fn test_all_ld_register_instructions() {
        use ux::u3;

        // Internal register order: A, F, B, C, D, E, H, L
        let initial = [0x9A, 0xB0, 0x12, 0x34, 0x56, 0x78, 0xC1, 0x23];

        // Opcode operand code -> internal register index.
        // None represents memory at (HL).
        let mapping: [Option<usize>; 8] = [
            Some(2),
            Some(3),
            Some(4),
            Some(5),
            Some(6),
            Some(7),
            None,
            Some(0),
        ];

        for opcode in 0x40u8..=0x7F {
            if opcode == 0x76 {
                continue; // HALT is not LD.
            }

            let mut cpu = Cpu::default();

            for (i, value) in initial.iter().enumerate() {
                cpu.reg.set_reg(u3::new(i as u8), *value);
            }

            // HL = 0xC123, pointing to writable RAM.
            assert_eq!(cpu.bus.write_byte(0xC123, 0xE5), Some(()));

            cpu.pc = 0xC000;

            let dst = ((opcode >> 3) & 0b111) as usize;
            let src = (opcode & 0b111) as usize;

            // Expected source value before execution.
            let value = match mapping[src] {
                Some(index) => initial[index],
                None => 0xE5,
            };

            let mut expected_regs = initial;
            let expected_memory = match mapping[dst] {
                Some(index) => {
                    expected_regs[index] = value;
                    0xE5
                }
                None => value,
            };

            assert!(
                load_register(&mut cpu, &opcode).is_ok(),
                "LD opcode {opcode:#04X} failed"
            );

            // Verify every register, including unchanged registers.
            for (i, expected) in expected_regs.iter().enumerate() {
                assert_eq!(
                    cpu.reg.get_reg(u3::new(i as u8)),
                    *expected,
                    "opcode {opcode:#04X}, register index {i}"
                );
            }

            // Verify memory writes and isolation.
            assert_eq!(
                cpu.bus.read_byte(0xC123),
                Some(expected_memory),
                "opcode {opcode:#04X}, memory"
            );

            // The handler itself must not advance PC.
            assert_eq!(cpu.pc, 0xC000);
        }
    }

    #[test]
    fn test_ld_memory_read_error() {
        use ux::u3;

        let mut cpu = Cpu::default();

        // HL points to unimplemented VRAM.
        cpu.reg.set_pair(u3::new(6), 0x8000);

        // LD B,(HL)
        let opcode = 0x46;

        assert_eq!(
            load_register(&mut cpu, &opcode).unwrap_err().kind(),
            ErrorKind::InvalidData
        );

        assert_eq!(cpu.reg.get_reg(u3::new(2)), 0);
    }

    #[test]
    fn test_ld_memory_write_error() {
        use ux::u3;

        let mut cpu = Cpu::default();

        cpu.reg.set_pair(u3::new(6), 0x8000);
        cpu.reg.set_reg(u3::new(2), 0x42);

        // LD (HL),B
        let opcode = 0x70;

        assert_eq!(
            load_register(&mut cpu, &opcode).unwrap_err().kind(),
            ErrorKind::InvalidData
        );
    }

    fn expected_alu(opcode: u8, a: u8, src: u8, carry_in: bool) -> (u8, u8) {
        let operation = (opcode >> 3) & 0b111;

        let (new_a, z, n, h, c) = match operation {
            // ADD and ADC
            0 | 1 => {
                let carry = u16::from(operation == 1 && carry_in);
                let sum = u16::from(a) + u16::from(src) + carry;
                let result = sum as u8;

                (
                    result,
                    result == 0,
                    false,
                    u16::from(a & 0x0F) + u16::from(src & 0x0F) + carry > 0x0F,
                    sum > 0xFF,
                )
            }

            // SUB, SBC, and CP
            2 | 3 | 7 => {
                let borrow: i16 = if operation == 3 && carry_in { 1 } else { 0 };

                let difference = i16::from(a) - i16::from(src) - borrow;
                let result = difference as u8;

                (
                    if operation == 7 { a } else { result },
                    result == 0,
                    true,
                    i16::from(a & 0x0F) < i16::from(src & 0x0F) + borrow,
                    difference < 0,
                )
            }

            // AND
            4 => {
                let result = a & src;
                (result, result == 0, false, true, false)
            }

            // XOR
            5 => {
                let result = a ^ src;
                (result, result == 0, false, false, false)
            }

            // OR
            6 => {
                let result = a | src;
                (result, result == 0, false, false, false)
            }

            _ => unreachable!(),
        };

        let flags =
            (u8::from(z) << 7) | (u8::from(n) << 6) | (u8::from(h) << 5) | (u8::from(c) << 4);

        (new_a, flags)
    }

    #[test]
    fn test_all_alu_opcodes() {
        use ux::u3;

        for opcode in 0x80u8..=0xBF {
            for a in [0x00u8, 0x01, 0x0F, 0x10, 0x7F, 0x80, 0xFF] {
                for carry_in in [false, true] {
                    for memory_value in [0x00u8, 0x01, 0x55, 0xFF] {
                        let mut cpu = Cpu::default();

                        // Internal register order:
                        // A, F, B, C, D, E, H, L
                        let initial = [a, 0x00, 0x0F, 0x01, 0xFF, 0x80, 0xC1, 0x23];

                        for (i, value) in initial.iter().enumerate() {
                            cpu.reg.set_reg(u3::new(i as u8), *value);
                        }

                        // Start with other flags set, ensuring the
                        // instruction correctly clears/replaces them.
                        cpu.reg.flags.z = true;
                        cpu.reg.flags.n = true;
                        cpu.reg.flags.h = true;
                        cpu.reg.flags.c = carry_in;
                        cpu.reg.update_flag_reg();

                        // HL = 0xC123: valid writable RAM.
                        assert_eq!(cpu.bus.write_byte(0xC123, memory_value), Some(()));

                        // Execute the opcode through the CPU decoder.
                        assert_eq!(cpu.bus.write_byte(0xC000, opcode), Some(()));
                        cpu.pc = 0xC000;

                        // Decode the source independently.
                        let src = match opcode & 0b111 {
                            0..=5 => initial[(opcode & 0b111) as usize + 2],
                            6 => memory_value,
                            7 => a,
                            _ => unreachable!(),
                        };

                        let (expected_a, expected_f) = expected_alu(opcode, a, src, carry_in);

                        assert!(
                            cpu.step().is_ok(),
                            "Execution failed: opcode={opcode:#04X}, \
                             A={a:#04X}, src={src:#04X}, \
                             carry={carry_in}"
                        );

                        // Accumulator result. CP must preserve A.
                        assert_eq!(
                            cpu.reg.get_reg(u3::new(0)),
                            expected_a,
                            "Wrong A: opcode={opcode:#04X}, \
                             A={a:#04X}, src={src:#04X}, \
                             carry={carry_in}"
                        );

                        // All four flags, including clearing old flags.
                        assert_eq!(
                            cpu.reg.get_reg(u3::new(1)),
                            expected_f,
                            "Wrong F: opcode={opcode:#04X}, \
                             A={a:#04X}, src={src:#04X}, \
                             carry={carry_in}"
                        );

                        // B, C, D, E, H, L must remain unchanged.
                        for i in 2..8 {
                            assert_eq!(
                                cpu.reg.get_reg(u3::new(i as u8)),
                                initial[i],
                                "Register {i} changed: opcode={opcode:#04X}"
                            );
                        }

                        // ALU instructions never write to (HL).
                        assert_eq!(
                            cpu.bus.read_byte(0xC123),
                            Some(memory_value),
                            "Memory changed: opcode={opcode:#04X}"
                        );

                        // Every instruction in this family is one byte.
                        assert_eq!(cpu.pc, 0xC001, "Wrong PC: opcode={opcode:#04X}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_alu_known_flag_cases() {
        use ux::u3;

        // (opcode, A, B, carry_in, expected_A, expected_F)
        let cases: [(u8, u8, u8, bool, u8, u8); 12] = [
            (0x80, 0xFF, 0x01, false, 0x00, 0xB0), // ADD: Z H C
            (0x88, 0xFF, 0x00, true, 0x00, 0xB0),  // ADC: Z H C
            (0x90, 0x00, 0x01, false, 0xFF, 0x70), // SUB: N H C
            (0x98, 0x00, 0x00, true, 0xFF, 0x70),  // SBC: N H C
            (0xA0, 0xF0, 0x0F, false, 0x00, 0xA0), // AND: Z H
            (0xA8, 0xF0, 0x0F, false, 0xFF, 0x00), // XOR
            (0xB0, 0xF0, 0x0F, false, 0xFF, 0x00), // OR
            (0xB8, 0x42, 0x42, false, 0x42, 0xC0), // CP: Z N
            (0x80, 0x0F, 0x01, false, 0x10, 0x20), // ADD: H
            (0x90, 0x10, 0x01, false, 0x0F, 0x60), // SUB: N H
            (0x98, 0x10, 0x0F, true, 0x00, 0xE0),  // SBC: Z N H
            (0x87, 0x80, 0x80, false, 0x00, 0x90), // ADD A,A: Z C
        ];

        for (opcode, a, b, carry, expected_a, expected_f) in cases {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, opcode);

            cpu.reg.set_reg(u3::new(0), a);
            cpu.reg.set_reg(u3::new(2), b);

            cpu.reg.flags.c = carry;
            cpu.reg.update_flag_reg();

            assert!(cpu.step().is_ok(), "Failed opcode {opcode:#04X}");

            assert_eq!(
                cpu.reg.get_reg(u3::new(0)),
                expected_a,
                "Wrong A for opcode {opcode:#04X}"
            );

            assert_eq!(
                cpu.reg.get_reg(u3::new(1)),
                expected_f,
                "Wrong flags for opcode {opcode:#04X}"
            );

            assert_eq!(cpu.pc, 0xC001);
        }
    }

    #[test]
    fn test_alu_hl_read_error() {
        use ux::u3;

        let mut cpu = Cpu::default();

        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0x86); // ADD A,(HL)

        cpu.reg.set_reg(u3::new(0), 0x42);
        cpu.reg.set_pair(u3::new(6), 0x8000);

        cpu.reg.flags.c = true;
        cpu.reg.update_flag_reg();

        let flags_before = cpu.reg.get_reg(u3::new(1));

        assert_eq!(cpu.step().unwrap_err().kind(), ErrorKind::InvalidData);

        // Opcode fetched, but operand access failed.
        assert_eq!(cpu.pc, 0xC001);

        // No accumulator or flag changes.
        assert_eq!(cpu.reg.get_reg(u3::new(0)), 0x42);
        assert_eq!(cpu.reg.get_reg(u3::new(1)), flags_before);
    }
}
