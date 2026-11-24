use crate::cpu::IntAct;

use super::{Cpu, cb::cb_prefix};
use std::io::{Error, ErrorKind};

use ux::*;

pub(super) fn read_operand(cpu: &mut Cpu, opr: u3) -> Result<u8, Error> {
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

pub(super) fn write_operand(cpu: &mut Cpu, opr: u3, val: u8) -> Result<(), Error> {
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
        let mut int: IntAct = IntAct::None;
        match byte {
            0x00 => Ok(()),
            0x07 => rlca(self),
            0x08 => ld_a16_sp(self),
            0x10 => Ok({
                self.fetch()?;
                self.stopped = true;
            }),
            0x0F => rrca(self),
            0x17 => rla(self),
            0x27 => daa(self),
            0x1F => rra(self),
            0x18 | 0x20 | 0x28 | 0x30 | 0x38 => c_rel_jump(self, &byte),
            0x2F => cpl(self),
            0x37 => scf(self),
            0x3F => ccf(self),
            0x01..=0x3F => match byte & 0xC7 {
                0x1 if byte & 0x8 == 0 => immediate_load_16(self, &byte),
                0x1 if byte & 0x8 != 0 => add_16(self, &byte),
                0x2 => indirect_load(self, &byte),
                0x3 => inc_dec_16(self, &byte),
                0x4 => increse(self, u3::new((byte & 0x38) >> 3)),
                0x5 => decrese(self, u3::new((byte & 0x38) >> 3)),
                0x6 => immediate_load(self, &byte),
                _ => Err(Error::new(
                    ErrorKind::Unsupported,
                    "instruction is not suported yet",
                )),
            },
            0x76 => Ok(self.halted = true),
            0x40..=0x7F => load_register(self, &byte),
            0x80..=0xBF => arithmetic_unit(self, &byte),
            0xC9 => uncond_ret(self),
            0xCB => cb_prefix(self),
            0xCD => uncond_call(self),
            0xC3 => abs_jump(self),
            0xE0 | 0xF0 | 0xE2 | 0xF2 | 0xEA | 0xFA => mem_trans(self, &byte),
            0xE8 => add_sp(self),
            0xE9 => Ok(self.pc = self.reg.get_pair(u3::new(6))),
            0xF3 => Ok({
                self.ime.0 = false;
                self.ime.1 = false;
                int = IntAct::Di;
            }),
            0xFB => Ok({
                self.ime.1 = true;
                int = IntAct::Ei
            }),
            0xF8 => ld_hl_sp(self),
            0xF9 => Ok(self.sp = self.reg.get_pair(u3::new(6))),
            0xD9 => reti(self),
            0xC2..=0xDA if (byte & 0xE7) == 0xC2 => c_abs_jump(self, &byte),
            0xC0..=0xD8 if (byte & 0xE7) == 0xC0 => cond_ret(self, &byte),
            0xC4..=0xDC if (byte & 0xE7) == 0xC4 => cond_call(self, &byte),
            0xC1..=0xF5 if (byte & 0xCB) == 0xC1 => stack_op(self, &byte),
            0xC6..=0xFE if (byte & 0xC7) == 0xC6 => immediate_alu(self, &byte),
            0xC7..=0xFF if (byte & 0xC7) == 0xC7 => restart(self, &byte),
            _ => Err(Error::new(
                ErrorKind::InvalidData,
                "instruction not valid yet",
            )),
        }?;
        self.ime.2 = int;
        Ok(())
    }
}

fn daa(cpu: &mut Cpu) -> Result<(), Error> {
    let (a, mut adj): (u8, u8) = (cpu.reg.get_reg(u3::new(0)), 0x0);
    if !cpu.reg.flags.n {
        if (a & 0x0F) > 0x09 || cpu.reg.flags.h {
            adj += 0x06;
        }
        if a > 0x99 || cpu.reg.flags.c {
            adj += 0x60;
            cpu.reg.flags.c = true;
        }
        cpu.reg.set_reg(u3::new(0), a.wrapping_add(adj));
        cpu.reg.flags.z = a.wrapping_add(adj) == 0;
        cpu.reg.flags.h = false;
    } else {
        if cpu.reg.flags.h {
            adj += 0x06;
        }
        if cpu.reg.flags.c {
            adj += 0x60;
        }
        cpu.reg.set_reg(u3::new(0), a.wrapping_sub(adj));
        cpu.reg.flags.z = a.wrapping_sub(adj) == 0;
        cpu.reg.flags.h = false;
    }
    cpu.reg.update_flag_reg();

    Ok(())
}

fn rlca(cpu: &mut Cpu) -> Result<(), Error> {
    let a = cpu.reg.get_reg(u3::new(0));
    let bit = (a >> 7) & 0x01;
    cpu.reg.set_reg(u3::new(0), a << 1 | bit);
    cpu.reg.flags.c = bit != 0;
    cpu.reg.flags.z = false;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn rrca(cpu: &mut Cpu) -> Result<(), Error> {
    let a = cpu.reg.get_reg(u3::new(0));
    let bit = (a & 0x01) << 7;
    cpu.reg.set_reg(u3::new(0), a >> 1 | bit);
    cpu.reg.flags.c = bit != 0;
    cpu.reg.flags.z = false;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn rla(cpu: &mut Cpu) -> Result<(), Error> {
    let a = cpu.reg.get_reg(u3::new(0));
    let bit = cpu.reg.flags.c as u8;
    cpu.reg.flags.c = (a >> 7) & 0x01 != 0;
    cpu.reg.set_reg(u3::new(0), a << 1 | bit);
    cpu.reg.flags.z = false;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn rra(cpu: &mut Cpu) -> Result<(), Error> {
    let a = cpu.reg.get_reg(u3::new(0));
    let bit = (cpu.reg.flags.c as u8) << 7;
    cpu.reg.flags.c = (a & 0x01) << 7 != 0;
    cpu.reg.set_reg(u3::new(0), a >> 1 | bit);
    cpu.reg.flags.z = false;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn c_rel_jump(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let jmp: i16 = i16::from(cpu.fetch()? as i8);
    fn jump(cpu: &mut Cpu, jmp: i16) {
        cpu.pc = if jmp >= 0 {
            cpu.pc.wrapping_add(jmp.abs() as u16)
        } else {
            cpu.pc.wrapping_sub(jmp.abs() as u16)
        }
    }
    match byte {
        0x18 => jump(cpu, jmp),
        0x20 => {
            if !cpu.reg.flags.z {
                jump(cpu, jmp);
            }
        }
        0x28 => {
            if cpu.reg.flags.z {
                jump(cpu, jmp);
            }
        }
        0x30 => {
            if !cpu.reg.flags.c {
                jump(cpu, jmp);
            }
        }
        0x38 => {
            if cpu.reg.flags.c {
                jump(cpu, jmp);
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn cpl(cpu: &mut Cpu) -> Result<(), Error> {
    cpu.reg.set_reg(u3::new(0), !cpu.reg.get_reg(u3::new(0)));
    cpu.reg.flags.n = true;
    cpu.reg.flags.h = true;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn scf(cpu: &mut Cpu) -> Result<(), Error> {
    cpu.reg.flags.c = true;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn ccf(cpu: &mut Cpu) -> Result<(), Error> {
    cpu.reg.flags.c = !cpu.reg.flags.c;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn immediate_load_16(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);
    let pair: u8 = (byte & 0b00110000) >> 4;

    match pair {
        0b00..=0b10 => Ok(cpu
            .reg
            .set_pair(u3::new(2 + 2 * pair), (high as u16) << 8 | low as u16)),
        0b11 => Ok(cpu.sp = (high as u16) << 8 | low as u16),
        _ => unreachable!(),
    }
}

fn add_16(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let (hl, pair): (u16, u8) = (cpu.reg.get_pair(u3::new(6)), (byte & 0b00110000) >> 4);
    let src: u16;
    match pair {
        0b00..=0b10 => src = cpu.reg.get_pair(u3::new(2 + 2 * pair)),
        0b11 => src = cpu.sp,
        _ => unreachable!(),
    }
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = (hl & 0x0FFF) + (src & 0x0FFF) > 0x0FFF;
    cpu.reg.flags.c = (hl as u32) + (src as u32) > 0xFFFF;
    cpu.reg.update_flag_reg();
    Ok(cpu.reg.set_pair(u3::new(6), hl.wrapping_add(src)))
}

fn indirect_load(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let addr: u16;
    match (byte & 0xF0) >> 4 {
        0b00 => addr = cpu.reg.get_pair(u3::new(2)),
        0b01 => addr = cpu.reg.get_pair(u3::new(4)),
        0b10 => {
            addr = cpu.reg.get_pair(u3::new(6));
            cpu.reg.set_pair(u3::new(6), addr.wrapping_add(1));
        }
        0b11 => {
            addr = cpu.reg.get_pair(u3::new(6));
            cpu.reg.set_pair(u3::new(6), addr.wrapping_sub(1));
        }
        _ => unreachable!(),
    }

    if (byte & 0x0F) == 0x2 {
        //MEM = A
        cpu.bus
            .write_byte(addr, cpu.reg.get_reg(u3::new(0)))
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?
    } else {
        cpu.reg.set_reg(
            u3::new(0),
            cpu.bus.read_byte(addr).ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?,
        )
    }

    Ok(())
}

fn inc_dec_16(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let (op, pair): (bool, u8) = (((byte & 0b00001000) >> 3) == 0, (byte & 0b00110000) >> 4);
    match pair {
        0b00..=0b10 => Ok(cpu.reg.set_pair(
            u3::new(2 + 2 * pair),
            if op {
                cpu.reg.get_pair(u3::new(2 + 2 * pair)).wrapping_add(1)
            } else {
                cpu.reg.get_pair(u3::new(2 + 2 * pair)).wrapping_sub(1)
            },
        )),
        0b11 => {
            cpu.sp = if op {
                cpu.sp.wrapping_add(1)
            } else {
                cpu.sp.wrapping_sub(1)
            };
            Ok(())
        }
        _ => unreachable!(),
    }
}

fn increse(cpu: &mut Cpu, opr: u3) -> Result<(), Error> {
    let val = read_operand(cpu, opr)?;
    cpu.reg.flags.z = val.wrapping_add(1) == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = (val & 0x0F) == 0x0F;
    cpu.reg.update_flag_reg();
    write_operand(cpu, opr, val.wrapping_add(1))
}

fn decrese(cpu: &mut Cpu, opr: u3) -> Result<(), Error> {
    let val = read_operand(cpu, opr)?;
    cpu.reg.flags.z = val.wrapping_sub(1) == 0;
    cpu.reg.flags.n = true;
    cpu.reg.flags.h = (val & 0x0F) == 0x00;
    cpu.reg.update_flag_reg();
    write_operand(cpu, opr, val.wrapping_sub(1))
}

fn immediate_load(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let val = cpu.fetch()?;
    write_operand(cpu, u3::new((byte & 0b000111000) >> 3), val)
}

fn load_register(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let val = read_operand(cpu, u3::new(byte & 0b000000111))?;
    write_operand(cpu, u3::new((byte & 0b000111000) >> 3), val)?;
    Ok(())
}

fn arithmetic_unit(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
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

fn stack_op(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    fn push(cpu: &mut Cpu, reg: u3) -> Result<(), Error> {
        cpu.sp = cpu.sp.wrapping_sub(1);
        cpu.bus
            .write_byte(cpu.sp, cpu.reg.get_reg(reg))
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;
        cpu.sp = cpu.sp.wrapping_sub(1);
        cpu.bus
            .write_byte(cpu.sp, cpu.reg.get_reg(reg + u3::new(1)))
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;

        Ok(())
    }
    fn pop(cpu: &mut Cpu, reg: u3) -> Result<(), Error> {
        let mut byte: u16 = 0x0;
        byte |= cpu.bus.read_byte(cpu.sp).ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))? as u16;
        cpu.sp = cpu.sp.wrapping_add(1);
        byte |= (cpu.bus.read_byte(cpu.sp).ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))? as u16)
            << 8;
        cpu.sp = cpu.sp.wrapping_add(1);
        cpu.reg.set_pair(reg, byte);
        cpu.reg.update_flags();
        Ok(())
    }

    let (pair, op): (u8, u8) = ((byte & 0x30) >> 4, (byte & 0x04) >> 2);
    match pair {
        0b00 => {
            if op == 0 {
                pop(cpu, u3::new(2))?;
            } else {
                push(cpu, u3::new(2))?;
            }
        }
        0b01 => {
            if op == 0 {
                pop(cpu, u3::new(4))?;
            } else {
                push(cpu, u3::new(4))?;
            }
        }
        0b10 => {
            if op == 0 {
                pop(cpu, u3::new(6))?;
            } else {
                push(cpu, u3::new(6))?;
            }
        }
        0b11 => {
            if op == 0 {
                pop(cpu, u3::new(0))?;
            } else {
                push(cpu, u3::new(0))?;
            }
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn uncond_ret(cpu: &mut Cpu) -> Result<(), Error> {
    let mut byte: u16 = 0x0;
    byte |= cpu.bus.read_byte(cpu.sp).ok_or(Error::new(
        ErrorKind::Unsupported,
        "memory region not suported yet",
    ))? as u16;
    cpu.sp = cpu.sp.wrapping_add(1);
    byte |= (cpu.bus.read_byte(cpu.sp).ok_or(Error::new(
        ErrorKind::Unsupported,
        "memory region not suported yet",
    ))? as u16)
        << 8;
    cpu.sp = cpu.sp.wrapping_add(1);
    cpu.pc = byte;
    Ok(())
}

fn uncond_call(cpu: &mut Cpu) -> Result<(), Error> {
    let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);

    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.bus
        .write_byte(cpu.sp, (cpu.pc >> 8) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.bus
        .write_byte(cpu.sp, (cpu.pc & 0xFF) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;

    cpu.pc = (high as u16) << 8 | low as u16;
    Ok(())
}

fn cond_ret(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let sel = (byte & 0x18) >> 3;
    match sel {
        0b00 => {
            if cpu.reg.flags.z {
                return Ok(());
            }
        }
        0b01 => {
            if !cpu.reg.flags.z {
                return Ok(());
            }
        }
        0b10 => {
            if cpu.reg.flags.c {
                return Ok(());
            }
        }
        0b11 => {
            if !cpu.reg.flags.c {
                return Ok(());
            }
        }
        _ => unreachable!(),
    }
    uncond_ret(cpu)?;
    Ok(())
}

fn cond_call(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let sel = (byte & 0x18) >> 3;
    let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);

    match sel {
        0b00 => {
            if cpu.reg.flags.z {
                return Ok(());
            }
        }
        0b01 => {
            if !cpu.reg.flags.z {
                return Ok(());
            }
        }
        0b10 => {
            if cpu.reg.flags.c {
                return Ok(());
            }
        }
        0b11 => {
            if !cpu.reg.flags.c {
                return Ok(());
            }
        }
        _ => unreachable!(),
    }

    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.bus
        .write_byte(cpu.sp, (cpu.pc >> 8) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.bus
        .write_byte(cpu.sp, (cpu.pc & 0xFF) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;

    cpu.pc = (high as u16) << 8 | low as u16;

    Ok(())
}

fn abs_jump(cpu: &mut Cpu) -> Result<(), Error> {
    let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);
    cpu.pc = (high as u16) << 8 | low as u16;
    Ok(())
}

fn c_abs_jump(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let sel = (byte & 0x18) >> 3;
    let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);

    match sel {
        0b00 => {
            if cpu.reg.flags.z {
                return Ok(());
            }
        }
        0b01 => {
            if !cpu.reg.flags.z {
                return Ok(());
            }
        }
        0b10 => {
            if cpu.reg.flags.c {
                return Ok(());
            }
        }
        0b11 => {
            if !cpu.reg.flags.c {
                return Ok(());
            }
        }
        _ => unreachable!(),
    }
    cpu.pc = (high as u16) << 8 | low as u16;
    Ok(())
}

fn immediate_alu(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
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

    let (opr, areg, a): (u8, u3, u8) = (
        cpu.fetch()?,
        u3::new(0b111),
        read_operand(cpu, u3::new(0b111))?,
    );
    let c = cpu.reg.flags.c as u8;
    match (*byte & 0b000111000) >> 3 {
        0b000 => add(cpu, areg, a, opr, 0),
        0b001 => add(cpu, areg, a, opr, c),
        0b010 => sub(cpu, areg, a, opr, 0),
        0b011 => sub(cpu, areg, a, opr, c),
        0b100 => and(cpu, areg, a, opr),
        0b101 => xor(cpu, areg, a, opr),
        0b110 => or(cpu, areg, a, opr),
        0b111 => Ok(comp(cpu, a, opr)),
        _ => unreachable!(),
    }
}

fn restart(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.bus
        .write_byte(cpu.sp, (cpu.pc >> 8) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.bus
        .write_byte(cpu.sp, (cpu.pc & 0xFF) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.pc = (byte & 0x38) as u16;
    Ok(())
}

fn ld_a16_sp(cpu: &mut Cpu) -> Result<(), Error> {
    let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);
    let addr = (high as u16) << 8 | low as u16;
    cpu.bus
        .write_byte(addr, (cpu.sp & 0xFF) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.bus
        .write_byte(addr.wrapping_add(1), ((cpu.sp & 0xFF00) >> 8) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    Ok(())
}

fn add_sp(cpu: &mut Cpu) -> Result<(), Error> {
    let (val, sp): (i8, u16) = (cpu.fetch()? as i8, cpu.sp);
    cpu.sp = cpu.sp.wrapping_add_signed(val as i16);
    cpu.reg.flags.z = false;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = ((sp & 0x0F) + (val as u8 & 0x0F) as u16) > 0x0F;
    cpu.reg.flags.c = ((sp & 0xFF) + (val as u8 & 0xFF) as u16) > 0xFF;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn ld_hl_sp(cpu: &mut Cpu) -> Result<(), Error> {
    let (val, sp): (i8, u16) = (cpu.fetch()? as i8, cpu.sp);
    cpu.reg
        .set_pair(u3::new(6), cpu.sp.wrapping_add_signed(val as i16));
    cpu.reg.flags.z = false;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = ((sp & 0x0F) + (val as u8 & 0x0F) as u16) > 0x0F;
    cpu.reg.flags.c = ((sp & 0xFF) + (val as u8 & 0xFF) as u16) > 0xFF;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn mem_trans(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    match byte {
        0xE0 => {
            let off = cpu.fetch()?;
            cpu.bus
                .write_byte(0xFF00 + off as u16, cpu.reg.get_reg(u3::new(0)))
                .ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?;
        }
        0xF0 => {
            let off = cpu.fetch()?;
            cpu.reg.set_reg(
                u3::new(0),
                cpu.bus.read_byte(0xFF00 + off as u16).ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?,
            );
        }
        0xE2 => {
            let off = cpu.reg.get_reg(u3::new(3));
            cpu.bus
                .write_byte(0xFF00 + off as u16, cpu.reg.get_reg(u3::new(0)))
                .ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?;
        }
        0xEA => {
            let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);
            cpu.bus
                .write_byte((high as u16) << 8 | low as u16, cpu.reg.get_reg(u3::new(0)))
                .ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?;
        }
        0xF2 => {
            let off = cpu.reg.get_reg(u3::new(3));
            cpu.reg.set_reg(
                u3::new(0),
                cpu.bus.read_byte(0xFF00 + off as u16).ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?,
            );
        }
        0xFA => {
            let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);
            cpu.reg.set_reg(
                u3::new(0),
                cpu.bus
                    .read_byte((high as u16) << 8 | low as u16)
                    .ok_or(Error::new(
                        ErrorKind::Unsupported,
                        "memory region not suported yet",
                    ))?,
            );
        }
        _ => unreachable!(),
    }
    Ok(())
}

fn reti(cpu: &mut Cpu) -> Result<(), Error> {
    uncond_ret(cpu)?;
    cpu.ime.0 = true;
    Ok(())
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

    #[test]
    fn test_all_immediate_load_instructions() {
        use ux::u3;

        // Opcode destination codes:
        // 0=B, 1=C, 2=D, 3=E, 4=H, 5=L, 6=(HL), 7=A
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

        let initial = [0x11, 0xB0, 0x22, 0x33, 0x44, 0x55, 0xC1, 0x23];

        for dst in 0u8..8 {
            let opcode = (dst << 3) | 0x06;
            let mut cpu = Cpu::default();

            for (i, value) in initial.iter().enumerate() {
                cpu.reg.set_reg(u3::new(i as u8), *value);
            }

            // HL initially points to writable RAM.
            assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC123);
            assert_eq!(cpu.bus.write_byte(0xC123, 0x77), Some(()));

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, opcode);
            cpu.bus.write_byte(0xC001, 0xAB);

            assert!(
                cpu.step().is_ok(),
                "Failed immediate load opcode {opcode:#04X}"
            );

            let mut expected = initial;
            let expected_memory = match mapping[dst as usize] {
                Some(index) => {
                    expected[index] = 0xAB;
                    0x77
                }
                None => 0xAB,
            };

            // Only the destination register should change.
            // F must remain unchanged.
            for (i, value) in expected.iter().enumerate() {
                assert_eq!(
                    cpu.reg.get_reg(u3::new(i as u8)),
                    *value,
                    "Opcode {opcode:#04X}, register index {i}"
                );
            }

            // Only LD (HL),d8 should modify memory.
            assert_eq!(
                cpu.bus.read_byte(0xC123),
                Some(expected_memory),
                "Wrong memory for opcode {opcode:#04X}"
            );

            // Opcode + immediate operand = 2 bytes.
            assert_eq!(cpu.pc, 0xC002, "Wrong PC for opcode {opcode:#04X}");
        }
    }

    #[test]
    fn test_immediate_load_fetch_error() {
        use ux::u3;

        let mut cpu = Cpu::default();

        // LD B,d8 at the end of echo RAM; next address is unsupported OAM.
        cpu.bus.write_byte(0xFDFF, 0x06);
        cpu.pc = 0xFDFF;

        cpu.reg.set_reg(u3::new(2), 0x42);
        cpu.reg.set_reg(u3::new(1), 0xB0);

        assert_eq!(cpu.step().unwrap_err().kind(), ErrorKind::UnexpectedEof);

        // Opcode fetched; immediate byte could not be fetched.
        assert_eq!(cpu.pc, 0xFE00);

        // Destination and flags remain unchanged.
        assert_eq!(cpu.reg.get_reg(u3::new(2)), 0x42);
        assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
    }

    #[test]
    fn test_immediate_load_memory_write_error() {
        use ux::u3;

        let mut cpu = Cpu::default();

        cpu.pc = 0xC000;

        cpu.bus.write_byte(0xC000, 0x36); // LD (HL),d8
        cpu.bus.write_byte(0xC001, 0xAB);

        // VRAM is not implemented.
        cpu.reg.set_pair(u3::new(6), 0x8000);
        cpu.reg.set_reg(u3::new(1), 0xB0);

        assert_eq!(cpu.step().unwrap_err().kind(), ErrorKind::InvalidData);

        // Both instruction bytes were fetched successfully.
        assert_eq!(cpu.pc, 0xC002);

        // HL and flags remain unchanged.
        assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x8000);
        assert_eq!(cpu.reg.get_reg(u3::new(1)), 0xB0);
    }

    #[test]
    fn test_all_inc_dec_opcodes() {
        use ux::u3;

        // 8 INC + 8 DEC instructions.
        for operation in [0x04u8, 0x05] {
            let is_dec = operation == 0x05;

            for operand in 0u8..8 {
                let opcode = (operand << 3) | operation;

                for value in [0x00u8, 0x01, 0x0E, 0x0F, 0x10, 0x1F, 0x20, 0x7F, 0xFF] {
                    for carry_in in [false, true] {
                        let mut cpu = Cpu::default();

                        // A, F, B, C, D, E, H, L
                        let initial = [0x80, 0x00, 0x11, 0x22, 0x33, 0x44, 0xC1, 0x23];

                        for (i, v) in initial.iter().enumerate() {
                            cpu.reg.set_reg(u3::new(i as u8), *v);
                        }

                        // Start with flags set, to check that
                        // Z/N/H are replaced and C is preserved.
                        cpu.reg.flags.z = true;
                        cpu.reg.flags.n = true;
                        cpu.reg.flags.h = true;
                        cpu.reg.flags.c = carry_in;
                        cpu.reg.update_flag_reg();

                        // Initialize memory at the original HL.
                        cpu.bus.write_byte(0xC123, 0xA5);

                        // Operand code -> internal register index.
                        let target = match operand {
                            0..=5 => Some((operand + 2) as usize),
                            6 => None,    // (HL)
                            7 => Some(0), // A
                            _ => unreachable!(),
                        };

                        match target {
                            Some(index) => {
                                cpu.reg.set_reg(u3::new(index as u8), value);
                            }
                            None => {
                                cpu.bus.write_byte(0xC123, value);
                            }
                        }

                        let before: [u8; 8] =
                            std::array::from_fn(|i| cpu.reg.get_reg(u3::new(i as u8)));

                        let result = if is_dec {
                            value.wrapping_sub(1)
                        } else {
                            value.wrapping_add(1)
                        };

                        let half_carry = if is_dec {
                            value & 0x0F == 0
                        } else {
                            value & 0x0F == 0x0F
                        };

                        let expected_f: u8 = (u8::from(result == 0) << 7)
                            | (u8::from(is_dec) << 6)
                            | (u8::from(half_carry) << 5)
                            | (u8::from(carry_in) << 4);

                        cpu.pc = 0xC000;
                        cpu.bus.write_byte(0xC000, opcode);

                        assert!(
                            cpu.step().is_ok(),
                            "Failed opcode={opcode:#04X}, \
                             value={value:#04X}, carry={carry_in}"
                        );

                        // Verify the result and all unchanged registers.
                        for i in 0..8 {
                            let expected = if i == 1 {
                                expected_f
                            } else if target == Some(i) {
                                result
                            } else {
                                before[i]
                            };

                            assert_eq!(
                                cpu.reg.get_reg(u3::new(i as u8)),
                                expected,
                                "Wrong register {i}: opcode={opcode:#04X}, \
                                 value={value:#04X}, carry={carry_in}"
                            );
                        }

                        // Only INC/DEC (HL) may modify memory.
                        assert_eq!(
                            cpu.bus.read_byte(0xC123),
                            Some(if operand == 6 { result } else { 0xA5 }),
                            "Wrong memory: opcode={opcode:#04X}"
                        );

                        // INC/DEC are one-byte instructions.
                        assert_eq!(cpu.pc, 0xC001, "Wrong PC: opcode={opcode:#04X}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_inc_dec_known_flag_cases() {
        use ux::u3;

        // opcode, original B, carry, expected B, expected F
        let cases = [
            (0x04u8, 0x0F, false, 0x10, 0x20), // INC: half-carry
            (0x04, 0xFF, true, 0x00, 0xB0),    // INC: zero, half-carry, C preserved
            (0x05, 0x10, false, 0x0F, 0x60),   // DEC: half-borrow
            (0x05, 0x00, true, 0xFF, 0x70),    // DEC: half-borrow, C preserved
            (0x05, 0x01, false, 0x00, 0xC0),   // DEC: zero
            (0x04, 0x01, true, 0x02, 0x10),    // INC: C preserved
        ];

        for (opcode, value, carry, expected_b, expected_f) in cases {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, opcode);

            cpu.reg.set_reg(u3::new(2), value); // B
            cpu.reg.flags.c = carry;
            cpu.reg.update_flag_reg();

            assert!(cpu.step().is_ok(), "Failed opcode {opcode:#04X}");

            assert_eq!(
                cpu.reg.get_reg(u3::new(2)),
                expected_b,
                "Wrong B for opcode {opcode:#04X}"
            );

            assert_eq!(
                cpu.reg.get_reg(u3::new(1)),
                expected_f,
                "Wrong F for opcode {opcode:#04X}"
            );

            assert_eq!(cpu.pc, 0xC001);
        }
    }

    #[test]
    fn test_inc_dec_hl_read_errors() {
        use ux::u3;

        for opcode in [0x34u8, 0x35] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, opcode);

            // Unimplemented VRAM.
            cpu.reg.set_pair(u3::new(6), 0x8000);
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let f_before = cpu.reg.get_reg(u3::new(1));

            assert_eq!(
                cpu.step().unwrap_err().kind(),
                ErrorKind::InvalidData,
                "Opcode {opcode:#04X}"
            );

            // Opcode fetch succeeds; operand read fails.
            assert_eq!(cpu.pc, 0xC001);

            // No changes before the failed read.
            assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x8000);
            assert_eq!(cpu.reg.get_reg(u3::new(1)), f_before);
        }
    }

    #[test]
    fn test_inc_dec_hl_write_errors() {
        use ux::u3;

        for opcode in [0x34u8, 0x35] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, opcode);

            // Cartridge ROM is readable but not writable.
            cpu.reg.set_pair(u3::new(6), 0x0000);

            let before = cpu
                .bus
                .read_byte(0x0000)
                .expect("Cartridge ROM should be readable");

            assert_eq!(
                cpu.step().unwrap_err().kind(),
                ErrorKind::InvalidData,
                "Opcode {opcode:#04X}"
            );

            // ROM data must remain unchanged.
            assert_eq!(cpu.bus.read_byte(0x0000), Some(before));
            assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x0000);
            assert_eq!(cpu.pc, 0xC001);
        }
    }

    #[test]
    fn test_all_16bit_inc_dec_instructions() {
        use ux::u3;

        // Pair codes: 0=BC, 1=DE, 2=HL, 3=SP
        for pair_code in 0u8..4 {
            for decrement in [false, true] {
                let opcode = (pair_code << 4) | if decrement { 0x0B } else { 0x03 };

                for value in [
                    0x0000u16, 0x0001, 0x00FF, 0x0100, 0x0FFF, 0x1000, 0x12FF, 0xFFFF,
                ] {
                    // Verify flags are preserved for different
                    // initial combinations.
                    for flags in [0x00u8, 0x10, 0xA0, 0xF0] {
                        let mut cpu = Cpu::default();

                        cpu.reg.set_pair(u3::new(2), 0x1234); // BC
                        cpu.reg.set_pair(u3::new(4), 0x5678); // DE
                        cpu.reg.set_pair(u3::new(6), 0xC123); // HL
                        cpu.sp = 0xFFFE;

                        cpu.reg.flags.z = flags & 0x80 != 0;
                        cpu.reg.flags.n = flags & 0x40 != 0;
                        cpu.reg.flags.h = flags & 0x20 != 0;
                        cpu.reg.flags.c = flags & 0x10 != 0;
                        cpu.reg.update_flag_reg();

                        // Set the selected pair to the test value.
                        if pair_code == 3 {
                            cpu.sp = value;
                        } else {
                            let index = 2 + pair_code * 2;
                            cpu.reg.set_pair(u3::new(index), value);
                        }

                        let before_pairs = [
                            cpu.reg.get_pair(u3::new(2)),
                            cpu.reg.get_pair(u3::new(4)),
                            cpu.reg.get_pair(u3::new(6)),
                        ];
                        let before_sp = cpu.sp;

                        // Check that changing HL itself does not
                        // modify memory at the address it contains.
                        cpu.bus.write_byte(0xC123, 0xAB);

                        cpu.pc = 0xC000;
                        cpu.bus.write_byte(0xC000, opcode);

                        let result = if decrement {
                            value.wrapping_sub(1)
                        } else {
                            value.wrapping_add(1)
                        };

                        assert!(
                            cpu.step().is_ok(),
                            "Failed opcode={opcode:#04X}, \
                             value={value:#06X}"
                        );

                        // Verify BC, DE, and HL.
                        for i in 0..3 {
                            let expected = if pair_code == i as u8 {
                                result
                            } else {
                                before_pairs[i]
                            };

                            let index = u3::new(2 + i as u8 * 2);

                            assert_eq!(
                                cpu.reg.get_pair(index),
                                expected,
                                "Wrong pair {i}: opcode={opcode:#04X}, \
                                 value={value:#06X}"
                            );
                        }

                        // Verify SP.
                        assert_eq!(
                            cpu.sp,
                            if pair_code == 3 { result } else { before_sp },
                            "Wrong SP: opcode={opcode:#04X}"
                        );

                        // 16-bit INC/DEC must preserve every flag.
                        assert_eq!(
                            cpu.reg.get_reg(u3::new(1)),
                            flags,
                            "Flags changed: opcode={opcode:#04X}"
                        );

                        // No memory modification, even for INC HL.
                        assert_eq!(
                            cpu.bus.read_byte(0xC123),
                            Some(0xAB),
                            "Memory changed: opcode={opcode:#04X}"
                        );

                        // Every instruction is one byte.
                        assert_eq!(cpu.pc, 0xC001, "Wrong PC: opcode={opcode:#04X}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_16bit_immediate_load_fetch_errors() {
        use ux::u3;

        for opcode in [0x01u8, 0x11, 0x21, 0x31] {
            // Test both failure positions.
            for fail_on_high_byte in [false, true] {
                let mut cpu = Cpu::default();

                cpu.reg.set_pair(u3::new(2), 0x1234);
                cpu.reg.set_pair(u3::new(4), 0x5678);
                cpu.reg.set_pair(u3::new(6), 0xC123);
                cpu.sp = 0xFFFE;

                cpu.reg.flags.z = true;
                cpu.reg.flags.c = true;
                cpu.reg.update_flag_reg();

                let original_f = cpu.reg.get_reg(u3::new(1));

                if fail_on_high_byte {
                    // Opcode at FDFE; low byte at FDFF.
                    // High byte at FE00 is unavailable (OAM).
                    cpu.pc = 0xFDFE;
                    cpu.bus.write_byte(0xFDFE, opcode);
                    cpu.bus.write_byte(0xFDFF, 0xAA);
                } else {
                    // Opcode at FDFF.
                    // Low byte at FE00 is unavailable (OAM).
                    cpu.pc = 0xFDFF;
                    cpu.bus.write_byte(0xFDFF, opcode);
                }

                assert_eq!(
                    cpu.step().unwrap_err().kind(),
                    ErrorKind::UnexpectedEof,
                    "Wrong error: opcode {opcode:#04X}, \
                     high_byte={fail_on_high_byte}"
                );

                // PC advances for successfully fetched bytes only.
                assert_eq!(cpu.pc, 0xFE00);

                // No destination may be modified.
                assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC123);
                assert_eq!(cpu.sp, 0xFFFE);

                // Flags remain unchanged.
                assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);
            }
        }
    }

    #[test]
    fn test_all_16bit_immediate_loads() {
        use ux::u3;

        // (opcode, low byte, high byte, expected value)
        let cases: [(u8, u8, u8, u16); 4] = [
            (0x01, 0x34, 0x12, 0x1234), // LD BC,0x1234
            (0x11, 0xCD, 0xAB, 0xABCD), // LD DE,0xABCD
            (0x21, 0x23, 0xC1, 0xC123), // LD HL,0xC123
            (0x31, 0xFE, 0xFF, 0xFFFE), // LD SP,0xFFFE
        ];

        for (opcode, low, high, expected_value) in cases {
            let mut cpu = Cpu::default();

            cpu.reg.set_pair(u3::new(2), 0x4567); // BC
            cpu.reg.set_pair(u3::new(4), 0x89AB); // DE
            cpu.reg.set_pair(u3::new(6), 0xC123); // HL
            cpu.sp = 0xFFF0;

            // Set flags and synchronize with F.
            cpu.reg.flags.z = true;
            cpu.reg.flags.n = false;
            cpu.reg.flags.h = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let original_pairs = [
                cpu.reg.get_pair(u3::new(2)),
                cpu.reg.get_pair(u3::new(4)),
                cpu.reg.get_pair(u3::new(6)),
            ];
            let original_sp = cpu.sp;
            let original_f = cpu.reg.get_reg(u3::new(1));

            // Verify this instruction doesn't write to (HL).
            assert_eq!(cpu.bus.write_byte(0xC123, 0x5A), Some(()));

            cpu.pc = 0xC000;
            assert_eq!(cpu.bus.write_byte(0xC000, opcode), Some(()));
            assert_eq!(cpu.bus.write_byte(0xC001, low), Some(()));
            assert_eq!(cpu.bus.write_byte(0xC002, high), Some(()));

            assert!(cpu.step().is_ok(), "Failed opcode {opcode:#04X}");

            let selected_pair = (opcode >> 4) & 0b11;

            // Verify BC, DE, and HL.
            for i in 0..3 {
                let index = u3::new(2 + i as u8 * 2);

                let expected = if selected_pair == i as u8 {
                    expected_value
                } else {
                    original_pairs[i]
                };

                assert_eq!(
                    cpu.reg.get_pair(index),
                    expected,
                    "Wrong pair {i} for opcode {opcode:#04X}"
                );
            }

            // Verify SP.
            assert_eq!(
                cpu.sp,
                if selected_pair == 3 {
                    expected_value
                } else {
                    original_sp
                },
                "Wrong SP for opcode {opcode:#04X}"
            );

            // Flags must remain unchanged.
            assert_eq!(
                cpu.reg.get_reg(u3::new(1)),
                original_f,
                "Flags changed for opcode {opcode:#04X}"
            );

            // Memory at HL must remain unchanged.
            assert_eq!(cpu.bus.read_byte(0xC123), Some(0x5A));

            // Opcode + low byte + high byte.
            assert_eq!(cpu.pc, 0xC003, "Wrong PC for opcode {opcode:#04X}");
        }
    }

    #[test]
    fn test_all_add_hl_instructions() {
        use ux::u3;

        for opcode in [0x09u8, 0x19, 0x29, 0x39] {
            for hl in [0x0000u16, 0x0001, 0x0FFF, 0x1000, 0x7FFF, 0x8000, 0xFFFF] {
                for source_value in [0x0000u16, 0x0001, 0x000F, 0x1000, 0x8000, 0xFFFF] {
                    for z_before in [false, true] {
                        let mut cpu = Cpu::default();

                        cpu.reg.set_pair(u3::new(2), 0x1234);
                        cpu.reg.set_pair(u3::new(4), 0x5678);
                        cpu.reg.set_pair(u3::new(6), hl);
                        cpu.sp = 0xFFFE;

                        // Set the selected source.
                        match opcode {
                            0x09 => cpu.reg.set_pair(u3::new(2), source_value),
                            0x19 => cpu.reg.set_pair(u3::new(4), source_value),
                            0x29 => {} // Source is HL itself.
                            0x39 => cpu.sp = source_value,
                            _ => unreachable!(),
                        }

                        let bc_before = cpu.reg.get_pair(u3::new(2));
                        let de_before = cpu.reg.get_pair(u3::new(4));
                        let sp_before = cpu.sp;

                        let src = match opcode {
                            0x09 => bc_before,
                            0x19 => de_before,
                            0x29 => hl,
                            0x39 => sp_before,
                            _ => unreachable!(),
                        };

                        // Initialize flags with N, H and C set.
                        // ADD HL must replace these but preserve Z.
                        cpu.reg.flags.z = z_before;
                        cpu.reg.flags.n = true;
                        cpu.reg.flags.h = true;
                        cpu.reg.flags.c = true;
                        cpu.reg.update_flag_reg();

                        // Independent reference calculation.
                        let sum = u32::from(hl) + u32::from(src);
                        let expected_hl = sum as u16;

                        let half_carry = u32::from(hl & 0x0FFF) + u32::from(src & 0x0FFF) > 0x0FFF;

                        let carry = sum > 0xFFFF;

                        let expected_f = (u8::from(z_before) << 7)
                            | (u8::from(half_carry) << 5)
                            | (u8::from(carry) << 4);

                        // Verify memory is never modified.
                        cpu.bus.write_byte(0xC123, 0xAB);

                        cpu.pc = 0xC000;
                        cpu.bus.write_byte(0xC000, opcode);

                        assert!(
                            cpu.step().is_ok(),
                            "Failed opcode={opcode:#04X}, \
                             HL={hl:#06X}, src={src:#06X}"
                        );

                        assert_eq!(
                            cpu.reg.get_pair(u3::new(6)),
                            expected_hl,
                            "Wrong HL: opcode={opcode:#04X}, \
                             HL={hl:#06X}, src={src:#06X}"
                        );

                        assert_eq!(
                            cpu.reg.get_reg(u3::new(1)),
                            expected_f,
                            "Wrong flags: opcode={opcode:#04X}, \
                             HL={hl:#06X}, src={src:#06X}"
                        );

                        // Source pairs and SP must not change.
                        assert_eq!(cpu.reg.get_pair(u3::new(2)), bc_before);
                        assert_eq!(cpu.reg.get_pair(u3::new(4)), de_before);
                        assert_eq!(cpu.sp, sp_before);

                        // Verify the boolean flag state too.
                        assert_eq!(cpu.reg.flags.z, z_before);
                        assert!(!cpu.reg.flags.n);
                        assert_eq!(cpu.reg.flags.h, half_carry);
                        assert_eq!(cpu.reg.flags.c, carry);

                        assert_eq!(cpu.bus.read_byte(0xC123), Some(0xAB));
                        assert_eq!(cpu.pc, 0xC001);
                    }
                }
            }
        }
    }

    #[test]
    fn test_add_hl_known_flag_cases() {
        use ux::u3;

        // opcode, initial HL, source, initial Z,
        // expected HL, expected F
        let cases: [(u8, u16, u16, bool, u16, u8); 7] = [
            (0x09, 0x1234, 0x0001, false, 0x1235, 0x00),
            (0x09, 0x0FFF, 0x0001, true, 0x1000, 0xA0),
            (0x19, 0xFFFF, 0x0001, false, 0x0000, 0x30),
            (0x29, 0x8000, 0x8000, true, 0x0000, 0x90),
            (0x29, 0x0FFF, 0x0FFF, false, 0x1FFE, 0x20),
            (0x39, 0xFFFF, 0x0001, true, 0x0000, 0xB0),
            (0x39, 0x1000, 0xF000, false, 0x0000, 0x10),
        ];

        for (opcode, hl, source, z, expected_hl, expected_f) in cases {
            let mut cpu = Cpu::default();

            cpu.reg.set_pair(u3::new(6), hl);

            match opcode {
                0x09 => cpu.reg.set_pair(u3::new(2), source),
                0x19 => cpu.reg.set_pair(u3::new(4), source),
                0x29 => {} // HL is both operands.
                0x39 => cpu.sp = source,
                _ => unreachable!(),
            }

            cpu.reg.flags.z = z;
            cpu.reg.flags.n = true;
            cpu.reg.flags.h = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, opcode);

            assert!(cpu.step().is_ok(), "Opcode {opcode:#04X}");

            assert_eq!(
                cpu.reg.get_pair(u3::new(6)),
                expected_hl,
                "Wrong HL for opcode {opcode:#04X}"
            );

            assert_eq!(
                cpu.reg.get_reg(u3::new(1)),
                expected_f,
                "Wrong F for opcode {opcode:#04X}"
            );

            assert_eq!(cpu.pc, 0xC001);
        }
    }

    #[test]
    fn test_all_indirect_load_instructions() {
        use ux::u3;

        for opcode in [0x02u8, 0x0A, 0x12, 0x1A, 0x22, 0x2A, 0x32, 0x3A] {
            let mut cpu = Cpu::default();

            cpu.reg.set_pair(u3::new(2), 0xC200); // BC
            cpu.reg.set_pair(u3::new(4), 0xC300); // DE
            cpu.reg.set_pair(u3::new(6), 0xC400); // HL
            cpu.reg.set_reg(u3::new(0), 0xA5); // A

            cpu.reg.flags.z = true;
            cpu.reg.flags.n = false;
            cpu.reg.flags.h = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let f_before = cpu.reg.get_reg(u3::new(1));

            // Initialize all possible memory targets.
            for addr in [0xC200, 0xC300, 0xC400] {
                assert_eq!(cpu.bus.write_byte(addr, 0x3C), Some(()));
            }

            cpu.pc = 0xC000;
            assert_eq!(cpu.bus.write_byte(0xC000, opcode), Some(()));

            let target_addr = match opcode >> 4 {
                0 => 0xC200,
                1 => 0xC300,
                2 | 3 => 0xC400,
                _ => unreachable!(),
            };

            let is_write = opcode & 0x0F == 0x02;

            let expected_hl = match opcode >> 4 {
                2 => 0xC401, // HL+
                3 => 0xC3FF, // HL-
                _ => 0xC400,
            };

            assert!(cpu.step().is_ok(), "Failed opcode {opcode:#04X}");

            // Verify accumulator.
            assert_eq!(
                cpu.reg.get_reg(u3::new(0)),
                if is_write { 0xA5 } else { 0x3C },
                "Wrong A for opcode {opcode:#04X}"
            );

            // Verify register pairs.
            assert_eq!(cpu.reg.get_pair(u3::new(2)), 0xC200);
            assert_eq!(cpu.reg.get_pair(u3::new(4)), 0xC300);
            assert_eq!(
                cpu.reg.get_pair(u3::new(6)),
                expected_hl,
                "Wrong HL for opcode {opcode:#04X}"
            );

            // Check all potential target locations.
            for addr in [0xC200, 0xC300, 0xC400] {
                let expected = if is_write && addr == target_addr {
                    0xA5
                } else {
                    0x3C
                };

                assert_eq!(
                    cpu.bus.read_byte(addr),
                    Some(expected),
                    "Wrong memory at {addr:#06X}, opcode {opcode:#04X}"
                );
            }

            // Flags must not change.
            assert_eq!(cpu.reg.get_reg(u3::new(1)), f_before);

            // One-byte instructions.
            assert_eq!(cpu.pc, 0xC001);
        }
    }

    #[test]
    fn test_indirect_load_hl_wrapping() {
        use ux::u3;

        // Successful LD A,(HL-) at HL = 0x0000.
        {
            let mut cpu = Cpu::default();

            let rom_byte = cpu
                .bus
                .read_byte(0x0000)
                .expect("Default cartridge ROM should be readable");

            cpu.reg.set_pair(u3::new(6), 0x0000);

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, 0x3A);

            assert!(cpu.step().is_ok());

            // Read from original address.
            assert_eq!(cpu.reg.get_reg(u3::new(0)), rom_byte);

            // Then decrement HL with wrapping.
            assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xFFFF);
            assert_eq!(cpu.pc, 0xC001);
        }

        // LD A,(HL+) at HL = 0xFFFF (the IE register).
        // Reading IE now succeeds, and HL still wraps to zero.
        {
            let mut cpu = Cpu::default();

            cpu.reg.set_pair(u3::new(6), 0xFFFF);
            cpu.reg.set_reg(u3::new(0), 0x42);
            assert_eq!(cpu.bus.write_byte(0xFFFF, 0xA5), Some(()));

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, 0x2A);

            assert!(cpu.step().is_ok());

            // Read the newly mapped IE register before incrementing HL.
            assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x0000);
            assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
            assert_eq!(cpu.pc, 0xC001);
        }
    }

    #[test]
    fn test_indirect_load_memory_errors() {
        use ux::u3;

        for opcode in [0x02u8, 0x0A, 0x12, 0x1A, 0x22, 0x2A, 0x32, 0x3A] {
            let mut cpu = Cpu::default();

            // All address sources point to unsupported VRAM.
            cpu.reg.set_pair(u3::new(2), 0x8000);
            cpu.reg.set_pair(u3::new(4), 0x8000);
            cpu.reg.set_pair(u3::new(6), 0x8000);

            cpu.reg.set_reg(u3::new(0), 0x42);

            cpu.reg.flags.z = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let f_before = cpu.reg.get_reg(u3::new(1));

            cpu.pc = 0xC000;
            cpu.bus.write_byte(0xC000, opcode);

            assert_eq!(
                cpu.step().unwrap_err().kind(),
                ErrorKind::Unsupported,
                "Wrong error for opcode {opcode:#04X}"
            );

            // A must remain unchanged on failed reads.
            assert_eq!(cpu.reg.get_reg(u3::new(0)), 0x42);

            // BC and DE never change.
            assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x8000);
            assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x8000);

            // HL updates before attempting memory access.
            let expected_hl = match opcode >> 4 {
                2 => 0x8001,
                3 => 0x7FFF,
                _ => 0x8000,
            };

            assert_eq!(
                cpu.reg.get_pair(u3::new(6)),
                expected_hl,
                "Wrong HL for opcode {opcode:#04X}"
            );

            assert_eq!(cpu.reg.get_reg(u3::new(1)), f_before);
            assert_eq!(cpu.pc, 0xC001);
        }
    }

    #[test]
    fn test_indirect_load_rom_write_error() {
        use ux::u3;

        let mut cpu = Cpu::default();

        cpu.reg.set_pair(u3::new(2), 0x0000); // BC
        cpu.reg.set_reg(u3::new(0), 0xAB); // A

        let before = cpu
            .bus
            .read_byte(0x0000)
            .expect("Cartridge ROM should be readable");

        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0x02); // LD (BC),A

        assert_eq!(cpu.step().unwrap_err().kind(), ErrorKind::Unsupported);

        // The ROM must remain unchanged.
        assert_eq!(cpu.bus.read_byte(0x0000), Some(before));

        // BC and A must remain unchanged.
        assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x0000);
        assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xAB);
        assert_eq!(cpu.pc, 0xC001);
    }

    #[test]
    fn test_all_accumulator_rotations() {
        use ux::u3;

        for opcode in [0x07u8, 0x0F, 0x17, 0x1F] {
            for a in 0u8..=255 {
                for carry_in in [false, true] {
                    let mut cpu = Cpu::default();

                    cpu.pc = 0xC000;
                    cpu.bus.write_byte(0xC000, opcode);

                    cpu.reg.set_reg(u3::new(0), a);
                    cpu.reg.set_pair(u3::new(2), 0x1234);
                    cpu.reg.set_pair(u3::new(4), 0x5678);
                    cpu.reg.set_pair(u3::new(6), 0xC123);
                    cpu.sp = 0xFFFE;

                    cpu.bus.write_byte(0xC123, 0xA5);

                    // Start with Z, N, H set to ensure
                    // every rotation clears them.
                    cpu.reg.flags.z = true;
                    cpu.reg.flags.n = true;
                    cpu.reg.flags.h = true;
                    cpu.reg.flags.c = carry_in;
                    cpu.reg.update_flag_reg();

                    let incoming = u8::from(carry_in);

                    let expected_a = match opcode {
                        0x07 => a.rotate_left(1),
                        0x0F => a.rotate_right(1),
                        0x17 => (a << 1) | incoming,
                        0x1F => (a >> 1) | (incoming << 7),
                        _ => unreachable!(),
                    };

                    let expected_c = match opcode {
                        0x07 | 0x17 => a & 0x80 != 0,
                        0x0F | 0x1F => a & 0x01 != 0,
                        _ => unreachable!(),
                    };

                    // Z, N and H must always be cleared.
                    let expected_f = if expected_c { 0x10 } else { 0x00 };

                    assert!(
                        cpu.step().is_ok(),
                        "Failed opcode={opcode:#04X}, \
                         A={a:#04X}, carry={carry_in}"
                    );

                    assert_eq!(
                        cpu.reg.get_reg(u3::new(0)),
                        expected_a,
                        "Wrong A: opcode={opcode:#04X}, \
                         A={a:#04X}, carry={carry_in}"
                    );

                    assert_eq!(
                        cpu.reg.get_reg(u3::new(1)),
                        expected_f,
                        "Wrong F: opcode={opcode:#04X}, \
                         A={a:#04X}, carry={carry_in}"
                    );

                    // Verify boolean flags too.
                    assert!(!cpu.reg.flags.z);
                    assert!(!cpu.reg.flags.n);
                    assert!(!cpu.reg.flags.h);
                    assert_eq!(cpu.reg.flags.c, expected_c);

                    // All other registers and SP stay unchanged.
                    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                    assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC123);
                    assert_eq!(cpu.sp, 0xFFFE);

                    // Rotations do not access or modify memory.
                    assert_eq!(cpu.bus.read_byte(0xC123), Some(0xA5));

                    // One-byte instruction.
                    assert_eq!(cpu.pc, 0xC001);
                }
            }
        }
    }

    #[test]
    fn test_all_relative_jumps() {
        use ux::u3;

        let opcodes = [0x18u8, 0x20, 0x28, 0x30, 0x38];

        for opcode in opcodes {
            // Every possible signed 8-bit offset.
            for offset in 0u8..=255 {
                // Different combinations of Z, N, H, C.
                for flags in [0x00u8, 0x10, 0x80, 0x90, 0xF0] {
                    let mut cpu = Cpu::default();

                    cpu.pc = 0xC000;
                    assert_eq!(cpu.bus.write_byte(0xC000, opcode), Some(()));
                    assert_eq!(cpu.bus.write_byte(0xC001, offset), Some(()));

                    cpu.reg.set_reg(u3::new(0), 0xA5);
                    cpu.reg.set_pair(u3::new(2), 0x1234);
                    cpu.reg.set_pair(u3::new(4), 0x5678);
                    cpu.reg.set_pair(u3::new(6), 0xC123);
                    cpu.sp = 0xFFFE;

                    cpu.reg.flags.z = flags & 0x80 != 0;
                    cpu.reg.flags.n = flags & 0x40 != 0;
                    cpu.reg.flags.h = flags & 0x20 != 0;
                    cpu.reg.flags.c = flags & 0x10 != 0;
                    cpu.reg.update_flag_reg();

                    let z = flags & 0x80 != 0;
                    let c = flags & 0x10 != 0;

                    let taken = match opcode {
                        0x18 => true,
                        0x20 => !z,
                        0x28 => z,
                        0x30 => !c,
                        0x38 => c,
                        _ => unreachable!(),
                    };

                    // Calculate expected PC independently.
                    // The offset is relative to the PC AFTER
                    // fetching both instruction bytes.
                    let expected_pc = if taken {
                        (0xC002i32 + i32::from(offset as i8)).rem_euclid(65536) as u16
                    } else {
                        0xC002
                    };

                    assert!(
                        cpu.step().is_ok(),
                        "JR failed: opcode={opcode:#04X}, \
                         offset={offset:#04X}, flags={flags:#04X}"
                    );

                    assert_eq!(
                        cpu.pc, expected_pc,
                        "Wrong PC: opcode={opcode:#04X}, \
                         offset={offset:#04X}, flags={flags:#04X}"
                    );

                    // JR must not modify registers or flags.
                    assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
                    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                    assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC123);
                    assert_eq!(cpu.sp, 0xFFFE);
                    assert_eq!(cpu.reg.get_reg(u3::new(1)), flags);
                }
            }
        }
    }

    #[test]
    fn test_relative_jump_pc_wrapping() {
        // Execute JR at the final two readable HRAM bytes.
        // After fetching, PC is 0xFFFF.
        let cases: [(u8, u16); 4] = [
            (0x01, 0x0000), // +1, wrap to zero
            (0x7F, 0x007E), // +127, wrap
            (0x80, 0xFF7F), // -128
            (0xFE, 0xFFFD), // -2, jump back to opcode
        ];

        for (offset, expected_pc) in cases {
            let mut cpu = Cpu::default();

            cpu.pc = 0xFFFD;
            assert_eq!(cpu.bus.write_byte(0xFFFD, 0x18), Some(()));
            assert_eq!(cpu.bus.write_byte(0xFFFE, offset), Some(()));

            assert!(cpu.step().is_ok(), "Offset {offset:#04X}");

            assert_eq!(cpu.pc, expected_pc, "Wrong PC for offset {offset:#04X}");
        }
    }

    #[test]
    fn test_relative_jump_offset_fetch_error() {
        use ux::u3;

        for opcode in [0x18u8, 0x20, 0x28, 0x30, 0x38] {
            let mut cpu = Cpu::default();

            // Opcode at 0xFDFF is readable; operand at 0xFE00 is not.
            cpu.pc = 0xFDFF;
            assert_eq!(cpu.bus.write_byte(0xFDFF, opcode), Some(()));

            cpu.reg.set_reg(u3::new(0), 0x42);
            cpu.reg.flags.z = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let f_before = cpu.reg.get_reg(u3::new(1));

            assert_eq!(
                cpu.step().unwrap_err().kind(),
                ErrorKind::UnexpectedEof,
                "Wrong error for opcode {opcode:#04X}"
            );

            // The offset must be fetched even when
            // the jump condition would be false.
            assert_eq!(cpu.pc, 0xFE00);
            assert_eq!(cpu.reg.get_reg(u3::new(0)), 0x42);
            assert_eq!(cpu.reg.get_reg(u3::new(1)), f_before);
        }
    }

    #[test]
    fn test_all_flag_operations() {
        use ux::u3;

        for opcode in [0x2Fu8, 0x37, 0x3F] {
            for a in 0u8..=255 {
                // All 16 possible Z, N, H, C combinations.
                for flag_bits in 0u8..16 {
                    let mut cpu = Cpu::default();

                    cpu.reg.set_reg(u3::new(0), a);
                    cpu.reg.set_pair(u3::new(2), 0x1234);
                    cpu.reg.set_pair(u3::new(4), 0x5678);
                    cpu.reg.set_pair(u3::new(6), 0xC123);
                    cpu.sp = 0xFFFE;

                    cpu.reg.flags.z = flag_bits & 0b1000 != 0;
                    cpu.reg.flags.n = flag_bits & 0b0100 != 0;
                    cpu.reg.flags.h = flag_bits & 0b0010 != 0;
                    cpu.reg.flags.c = flag_bits & 0b0001 != 0;
                    cpu.reg.update_flag_reg();

                    let original_f = flag_bits << 4;

                    cpu.pc = 0xC000;
                    assert_eq!(cpu.bus.write_byte(0xC000, opcode), Some(()));
                    assert_eq!(cpu.bus.write_byte(0xC123, 0xA5), Some(()));

                    let expected_a = match opcode {
                        0x2F => !a, // CPL
                        _ => a,     // SCF and CCF
                    };

                    let expected_f = match opcode {
                        // CPL: preserve Z/C, set N/H.
                        0x2F => (original_f & 0x90) | 0x60,

                        // SCF: preserve Z, set C, clear N/H.
                        0x37 => (original_f & 0x80) | 0x10,

                        // CCF: preserve Z, toggle C, clear N/H.
                        0x3F => (original_f & 0x80) | ((original_f ^ 0x10) & 0x10),

                        _ => unreachable!(),
                    };

                    assert!(
                        cpu.step().is_ok(),
                        "Execution failed: opcode={opcode:#04X}, \
                         A={a:#04X}, F={original_f:#04X}"
                    );

                    // Accumulator.
                    assert_eq!(
                        cpu.reg.get_reg(u3::new(0)),
                        expected_a,
                        "Wrong A: opcode={opcode:#04X}, \
                         A={a:#04X}, F={original_f:#04X}"
                    );

                    // F register.
                    assert_eq!(
                        cpu.reg.get_reg(u3::new(1)),
                        expected_f,
                        "Wrong F: opcode={opcode:#04X}, \
                         A={a:#04X}, F={original_f:#04X}"
                    );

                    // Boolean flags must agree with F.
                    assert_eq!(cpu.reg.flags.z, expected_f & 0x80 != 0);
                    assert_eq!(cpu.reg.flags.n, expected_f & 0x40 != 0);
                    assert_eq!(cpu.reg.flags.h, expected_f & 0x20 != 0);
                    assert_eq!(cpu.reg.flags.c, expected_f & 0x10 != 0);

                    // Unrelated registers stay unchanged.
                    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                    assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC123);
                    assert_eq!(cpu.sp, 0xFFFE);

                    // Memory must not change.
                    assert_eq!(cpu.bus.read_byte(0xC123), Some(0xA5));

                    // All three instructions are one byte.
                    assert_eq!(cpu.pc, 0xC001);
                }
            }
        }
    }

    #[test]
    fn test_flag_operations_sequence() {
        use ux::u3;

        let mut cpu = Cpu::default();

        cpu.pc = 0xC000;
        cpu.reg.set_reg(u3::new(0), 0x55);

        // Initial flags: Z=1, N=1, H=0, C=0.
        cpu.reg.flags.z = true;
        cpu.reg.flags.n = true;
        cpu.reg.flags.h = false;
        cpu.reg.flags.c = false;
        cpu.reg.update_flag_reg();

        // SCF -> CCF -> CPL -> CPL
        let instructions = [
            (0x37u8, 0x55u8, 0x90u8),
            (0x3F, 0x55, 0x80),
            (0x2F, 0xAA, 0xE0),
            (0x2F, 0x55, 0xE0),
        ];

        for (i, &(opcode, _, _)) in instructions.iter().enumerate() {
            assert_eq!(cpu.bus.write_byte(0xC000 + i as u16, opcode), Some(()));
        }

        for (i, &(_, expected_a, expected_f)) in instructions.iter().enumerate() {
            assert!(cpu.step().is_ok());

            assert_eq!(
                cpu.reg.get_reg(u3::new(0)),
                expected_a,
                "Wrong A after instruction {i}"
            );

            assert_eq!(
                cpu.reg.get_reg(u3::new(1)),
                expected_f,
                "Wrong F after instruction {i}"
            );

            assert_eq!(cpu.pc, 0xC001 + i as u16);
        }
    }

    #[test]
    fn test_daa_exhaustive() {
        use ux::u3;

        for a in 0u8..=255 {
            for bits in 0u8..16 {
                let mut cpu = Cpu::default();

                let n = bits & 0b0100 != 0;
                let h = bits & 0b0010 != 0;
                let c = bits & 0b0001 != 0;

                cpu.reg.set_reg(u3::new(0), a);
                cpu.reg.set_pair(u3::new(2), 0x1234);
                cpu.reg.set_pair(u3::new(4), 0x5678);
                cpu.reg.set_pair(u3::new(6), 0xC123);
                cpu.sp = 0xFFFE;

                cpu.reg.flags.z = bits & 0b1000 != 0;
                cpu.reg.flags.n = n;
                cpu.reg.flags.h = h;
                cpu.reg.flags.c = c;
                cpu.reg.update_flag_reg();

                cpu.pc = 0xC000;
                assert_eq!(cpu.bus.write_byte(0xC000, 0x27), Some(()));
                assert_eq!(cpu.bus.write_byte(0xC123, 0xA5), Some(()));

                // Independent expected-value calculation.
                let low_adjust = h || (!n && (a & 0x0F) > 9);
                let high_adjust = c || (!n && a > 0x99);

                let adjustment =
                    (if low_adjust { 0x06u8 } else { 0 }) + (if high_adjust { 0x60u8 } else { 0 });

                let expected_a = if n {
                    a.wrapping_sub(adjustment)
                } else {
                    a.wrapping_add(adjustment)
                };

                let expected_c = c || (!n && a > 0x99);
                let expected_f = (if expected_a == 0 { 0x80 } else { 0 })
                    | (if n { 0x40 } else { 0 })
                    | (if expected_c { 0x10 } else { 0 });

                assert!(
                    cpu.step().is_ok(),
                    "DAA failed for A={a:#04X}, flags={bits:04b}"
                );

                assert_eq!(
                    cpu.reg.get_reg(u3::new(0)),
                    expected_a,
                    "Wrong A: initial A={a:#04X}, flags={bits:04b}"
                );

                assert_eq!(
                    cpu.reg.get_reg(u3::new(1)),
                    expected_f,
                    "Wrong F: initial A={a:#04X}, flags={bits:04b}"
                );

                assert_eq!(cpu.reg.flags.z, expected_a == 0);
                assert_eq!(cpu.reg.flags.n, n);
                assert!(!cpu.reg.flags.h);
                assert_eq!(cpu.reg.flags.c, expected_c);

                // Unrelated CPU state must be preserved.
                assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC123);
                assert_eq!(cpu.sp, 0xFFFE);
                assert_eq!(cpu.bus.read_byte(0xC123), Some(0xA5));

                // DAA is a one-byte instruction.
                assert_eq!(cpu.pc, 0xC001);
            }
        }
    }

    #[test]
    fn test_daa_known_results() {
        use ux::u3;

        // (A before, F before, A after, F after)
        let cases: [(u8, u8, u8, u8); 6] = [
            (0x3C, 0x00, 0x42, 0x00), // 15 + 27
            (0x0A, 0x00, 0x10, 0x00), // Low digit correction
            (0x9A, 0x00, 0x00, 0x90), // 99 + 1
            (0x1B, 0x60, 0x15, 0x40), // 42 - 27
            (0x06, 0x60, 0x00, 0xC0), // Subtraction produces zero
            (0xFF, 0x70, 0x99, 0x50), // Both subtraction corrections
        ];

        for (a, f, expected_a, expected_f) in cases {
            let mut cpu = Cpu::default();
            cpu.pc = 0xC000;

            cpu.reg.set_reg(u3::new(0), a);
            cpu.reg.flags.z = f & 0x80 != 0;
            cpu.reg.flags.n = f & 0x40 != 0;
            cpu.reg.flags.h = f & 0x20 != 0;
            cpu.reg.flags.c = f & 0x10 != 0;
            cpu.reg.update_flag_reg();

            assert_eq!(cpu.bus.write_byte(0xC000, 0x27), Some(()));

            cpu.step().unwrap();

            assert_eq!(cpu.reg.get_reg(u3::new(0)), expected_a);
            assert_eq!(cpu.reg.get_reg(u3::new(1)), expected_f);
            assert_eq!(cpu.pc, 0xC001);
        }
    }

    #[test]
    fn test_push_all_pairs() {
        use ux::u3;

        for (opcode, reg) in [
            (0xC5u8, 2u8), // PUSH BC
            (0xD5, 4),     // PUSH DE
            (0xE5, 6),     // PUSH HL
            (0xF5, 0),     // PUSH AF
        ] {
            for flag_bits in 0u8..16 {
                let mut cpu = Cpu::default();

                cpu.pc = 0xC100;
                cpu.sp = 0xD000;

                cpu.reg.set_reg(u3::new(0), 0xA5);
                cpu.reg.set_pair(u3::new(2), 0x1234);
                cpu.reg.set_pair(u3::new(4), 0x5678);
                cpu.reg.set_pair(u3::new(6), 0x9ABC);

                cpu.reg.flags.z = flag_bits & 0b1000 != 0;
                cpu.reg.flags.n = flag_bits & 0b0100 != 0;
                cpu.reg.flags.h = flag_bits & 0b0010 != 0;
                cpu.reg.flags.c = flag_bits & 0b0001 != 0;
                cpu.reg.update_flag_reg();

                let original_pairs = [
                    cpu.reg.get_pair(u3::new(0)),
                    cpu.reg.get_pair(u3::new(2)),
                    cpu.reg.get_pair(u3::new(4)),
                    cpu.reg.get_pair(u3::new(6)),
                ];

                let value = cpu.reg.get_pair(u3::new(reg));

                assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));

                cpu.step().unwrap();

                assert_eq!(cpu.pc, 0xC101);
                assert_eq!(cpu.sp, 0xCFFE);

                // Low byte at lower address.
                assert_eq!(cpu.bus.read_byte(0xCFFE), Some(value as u8));

                // High byte at higher address.
                assert_eq!(cpu.bus.read_byte(0xCFFF), Some((value >> 8) as u8));

                // PUSH must not modify registers or flags.
                for (i, index) in [0u8, 2, 4, 6].into_iter().enumerate() {
                    assert_eq!(
                        cpu.reg.get_pair(u3::new(index)),
                        original_pairs[i],
                        "PUSH {opcode:#04X}, flags={flag_bits:04b}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_pop_all_pairs() {
        use ux::u3;

        for (opcode, reg) in [
            (0xC1u8, 2u8), // POP BC
            (0xD1, 4),     // POP DE
            (0xE1, 6),     // POP HL
            (0xF1, 0),     // POP AF
        ] {
            for value in [0x0000u16, 0x1234, 0xABCD, 0xFF0F, 0xFFFF] {
                for flag_bits in 0u8..16 {
                    let mut cpu = Cpu::default();

                    cpu.pc = 0xC100;
                    cpu.sp = 0xD000;

                    cpu.reg.set_reg(u3::new(0), 0xA5);
                    cpu.reg.set_pair(u3::new(2), 0x1122);
                    cpu.reg.set_pair(u3::new(4), 0x3344);
                    cpu.reg.set_pair(u3::new(6), 0x5566);

                    cpu.reg.flags.z = flag_bits & 0b1000 != 0;
                    cpu.reg.flags.n = flag_bits & 0b0100 != 0;
                    cpu.reg.flags.h = flag_bits & 0b0010 != 0;
                    cpu.reg.flags.c = flag_bits & 0b0001 != 0;
                    cpu.reg.update_flag_reg();

                    let original_f = cpu.reg.get_reg(u3::new(1));

                    let before = [
                        cpu.reg.get_pair(u3::new(0)),
                        cpu.reg.get_pair(u3::new(2)),
                        cpu.reg.get_pair(u3::new(4)),
                        cpu.reg.get_pair(u3::new(6)),
                    ];

                    assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));
                    assert_eq!(cpu.bus.write_byte(0xD000, value as u8), Some(()));
                    assert_eq!(cpu.bus.write_byte(0xD001, (value >> 8) as u8), Some(()));

                    cpu.step().unwrap();

                    let expected_value = if reg == 0 {
                        // POP AF discards F's low nibble.
                        value & 0xFFF0
                    } else {
                        value
                    };

                    assert_eq!(
                        cpu.reg.get_pair(u3::new(reg)),
                        expected_value,
                        "POP {opcode:#04X}, value={value:#06X}"
                    );

                    assert_eq!(cpu.sp, 0xD002);
                    assert_eq!(cpu.pc, 0xC101);

                    // Other register pairs must remain unchanged.
                    for (i, index) in [0u8, 2, 4, 6].into_iter().enumerate() {
                        if index != reg {
                            assert_eq!(cpu.reg.get_pair(u3::new(index)), before[i]);
                        }
                    }

                    let expected_f = if reg == 0 {
                        (value as u8) & 0xF0
                    } else {
                        original_f
                    };

                    assert_eq!(cpu.reg.get_reg(u3::new(1)), expected_f);

                    // Verify boolean flags, including after POP AF.
                    assert_eq!(cpu.reg.flags.z, expected_f & 0x80 != 0);
                    assert_eq!(cpu.reg.flags.n, expected_f & 0x40 != 0);
                    assert_eq!(cpu.reg.flags.h, expected_f & 0x20 != 0);
                    assert_eq!(cpu.reg.flags.c, expected_f & 0x10 != 0);

                    // POP must not erase stack memory.
                    assert_eq!(cpu.bus.read_byte(0xD000), Some(value as u8));
                    assert_eq!(cpu.bus.read_byte(0xD001), Some((value >> 8) as u8));
                }
            }
        }
    }

    #[test]
    fn test_stack_roundtrip() {
        use ux::u3;

        for (push_op, pop_op, reg) in [
            (0xC5u8, 0xC1u8, 2u8),
            (0xD5, 0xD1, 4),
            (0xE5, 0xE1, 6),
            (0xF5, 0xF1, 0),
        ] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC100;
            cpu.sp = 0xD000;

            cpu.reg.set_reg(u3::new(0), 0x77);
            cpu.reg.set_pair(u3::new(2), 0x1234);
            cpu.reg.set_pair(u3::new(4), 0x5678);
            cpu.reg.set_pair(u3::new(6), 0x9ABC);

            cpu.reg.flags.z = true;
            cpu.reg.flags.n = false;
            cpu.reg.flags.h = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let original = cpu.reg.get_pair(u3::new(reg));

            assert_eq!(cpu.bus.write_byte(0xC100, push_op), Some(()));
            assert_eq!(cpu.bus.write_byte(0xC101, pop_op), Some(()));

            // PUSH
            cpu.step().unwrap();
            assert_eq!(cpu.sp, 0xCFFE);

            // Overwrite source pair to prove POP restores it.
            cpu.reg.set_pair(u3::new(reg), 0);

            if reg == 0 {
                cpu.reg.update_flags();
            }

            // POP
            cpu.step().unwrap();

            assert_eq!(cpu.reg.get_pair(u3::new(reg)), original);
            assert_eq!(cpu.sp, 0xD000);
            assert_eq!(cpu.pc, 0xC102);

            if reg == 0 {
                // AF flags restored and synchronized.
                assert!(cpu.reg.flags.z);
                assert!(!cpu.reg.flags.n);
                assert!(cpu.reg.flags.h);
                assert!(cpu.reg.flags.c);
            }
        }
    }

    #[test]
    fn test_push_memory_errors() {
        use std::io::ErrorKind;
        use ux::u3;

        // First write fails in unsupported VRAM.
        {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC100;
            cpu.sp = 0x8001;
            cpu.reg.set_pair(u3::new(2), 0x1234);

            assert_eq!(cpu.bus.write_byte(0xC100, 0xC5), Some(()));

            let error = cpu.step().unwrap_err();

            assert_eq!(error.kind(), ErrorKind::Unsupported);
            assert_eq!(cpu.pc, 0xC101);
            assert_eq!(cpu.sp, 0x8000);
            assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
        }

        // First write succeeds, second write fails.
        {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC100;
            cpu.sp = 0xC001;
            cpu.reg.set_pair(u3::new(2), 0x1234);

            assert_eq!(cpu.bus.write_byte(0xC100, 0xC5), Some(()));

            let error = cpu.step().unwrap_err();

            assert_eq!(error.kind(), ErrorKind::Unsupported);
            assert_eq!(cpu.pc, 0xC101);
            assert_eq!(cpu.sp, 0xBFFF);

            // High byte was already written at 0xC000.
            assert_eq!(cpu.bus.read_byte(0xC000), Some(0x12));

            assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
        }
    }

    #[test]
    fn test_push_sp_wraps_through_new_ie_register() {
        use ux::u3;

        let mut cpu = Cpu::default();
        cpu.pc = 0xC100;
        cpu.sp = 0x0000;
        cpu.reg.set_pair(u3::new(2), 0x1234);
        assert_eq!(cpu.bus.write_byte(0xC100, 0xC5), Some(()));

        assert!(cpu.step().is_ok());
        assert_eq!(cpu.sp, 0xFFFE);
        assert_eq!(cpu.pc, 0xC101);
        assert_eq!(cpu.bus.read_byte(0xFFFF), Some(0x12));
        assert_eq!(cpu.bus.read_byte(0xFFFE), Some(0x34));
    }

    #[test]
    fn test_pop_memory_errors() {
        use std::io::ErrorKind;
        use ux::u3;

        for (opcode, reg) in [
            (0xC1u8, 2u8), // POP BC
            (0xF1, 0),     // POP AF
        ] {
            for second_read_fails in [false, true] {
                let mut cpu = Cpu::default();

                cpu.pc = 0xC100;
                cpu.sp = if second_read_fails { 0xFDFF } else { 0xFE00 };

                cpu.reg.set_reg(u3::new(0), 0xA5);
                cpu.reg.set_pair(u3::new(2), 0x1234);

                cpu.reg.flags.z = true;
                cpu.reg.flags.n = false;
                cpu.reg.flags.h = true;
                cpu.reg.flags.c = false;
                cpu.reg.update_flag_reg();

                let original_pair = cpu.reg.get_pair(u3::new(reg));
                let original_f = cpu.reg.get_reg(u3::new(1));

                assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));

                if second_read_fails {
                    assert_eq!(cpu.bus.write_byte(0xFDFF, 0xFF), Some(()));
                }

                let error = cpu.step().unwrap_err();

                assert_eq!(error.kind(), ErrorKind::Unsupported);

                assert_eq!(cpu.pc, 0xC101);
                assert_eq!(cpu.sp, 0xFE00);

                // Neither POP BC nor POP AF should
                // modify registers on a failed read.
                assert_eq!(cpu.reg.get_pair(u3::new(reg)), original_pair);
                assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);
            }
        }
    }

    fn expected_call_ret_taken(opcode: u8, z: bool, c: bool) -> bool {
        match opcode {
            0xCD | 0xC9 => true,
            0xC4 | 0xC0 => !z,
            0xCC | 0xC8 => z,
            0xD4 | 0xD0 => !c,
            0xDC | 0xD8 => c,
            _ => panic!("Unexpected CALL/RET opcode: {opcode:#04X}"),
        }
    }

    #[test]
    fn test_call_all_conditions() {
        use ux::u3;

        for opcode in [0xCDu8, 0xC4, 0xCC, 0xD4, 0xDC] {
            // Test all 16 combinations of Z, N, H and C.
            for bits in 0u8..16 {
                let mut cpu = Cpu::default();
                cpu.pc = 0xC1A0;
                cpu.sp = 0xD000;

                cpu.reg.set_reg(u3::new(0), 0xA5);
                cpu.reg.set_pair(u3::new(2), 0x1234);
                cpu.reg.set_pair(u3::new(4), 0x5678);
                cpu.reg.set_pair(u3::new(6), 0x9ABC);

                let z = bits & 0b1000 != 0;
                let c = bits & 0b0001 != 0;

                cpu.reg.flags.z = z;
                cpu.reg.flags.n = bits & 0b0100 != 0;
                cpu.reg.flags.h = bits & 0b0010 != 0;
                cpu.reg.flags.c = c;
                cpu.reg.update_flag_reg();

                let original_af = cpu.reg.get_pair(u3::new(0));

                // CALL 0xC3A7 at 0xC1A0.
                // Return address must be 0xC1A3.
                for (address, value) in [
                    (0xC1A0, opcode),
                    (0xC1A1, 0xA7),
                    (0xC1A2, 0xC3),
                    (0xCFFE, 0x5A),
                    (0xCFFF, 0xA5),
                ] {
                    assert_eq!(cpu.bus.write_byte(address, value), Some(()));
                }

                let taken = expected_call_ret_taken(opcode, z, c);

                cpu.step().unwrap();

                assert_eq!(
                    cpu.pc,
                    if taken { 0xC3A7 } else { 0xC1A3 },
                    "CALL opcode={opcode:#04X}, flags={bits:04b}"
                );

                assert_eq!(cpu.sp, if taken { 0xCFFE } else { 0xD000 });

                // If taken, high and low return-address bytes
                // must be pushed in the correct locations.
                // If not taken, stack memory must be untouched.
                assert_eq!(
                    cpu.bus.read_byte(0xCFFE),
                    Some(if taken { 0xA3 } else { 0x5A })
                );

                assert_eq!(
                    cpu.bus.read_byte(0xCFFF),
                    Some(if taken { 0xC1 } else { 0xA5 })
                );

                // CALL never modifies registers or flags.
                assert_eq!(cpu.reg.get_pair(u3::new(0)), original_af);
                assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);
                assert_eq!(cpu.reg.flags.z, z);
                assert_eq!(cpu.reg.flags.c, c);
                assert_eq!(cpu.reg.get_reg(u3::new(1)), bits << 4);
            }
        }
    }

    #[test]
    fn test_ret_all_conditions() {
        use ux::u3;

        for opcode in [0xC9u8, 0xC0, 0xC8, 0xD0, 0xD8] {
            for bits in 0u8..16 {
                let mut cpu = Cpu::default();
                cpu.pc = 0xC210;

                let z = bits & 0b1000 != 0;
                let c = bits & 0b0001 != 0;
                let taken = expected_call_ret_taken(opcode, z, c);

                // An untaken RET must not read the stack.
                // Make SP inaccessible to catch incorrect reads.
                cpu.sp = if taken { 0xD000 } else { 0xFFFF };

                cpu.reg.set_reg(u3::new(0), 0xA5);
                cpu.reg.set_pair(u3::new(2), 0x1234);
                cpu.reg.set_pair(u3::new(4), 0x5678);
                cpu.reg.set_pair(u3::new(6), 0x9ABC);

                cpu.reg.flags.z = z;
                cpu.reg.flags.n = bits & 0b0100 != 0;
                cpu.reg.flags.h = bits & 0b0010 != 0;
                cpu.reg.flags.c = c;
                cpu.reg.update_flag_reg();

                let original_af = cpu.reg.get_pair(u3::new(0));

                // Return target: 0xC3E7.
                assert_eq!(cpu.bus.write_byte(0xC210, opcode), Some(()));
                assert_eq!(cpu.bus.write_byte(0xD000, 0xE7), Some(()));
                assert_eq!(cpu.bus.write_byte(0xD001, 0xC3), Some(()));

                cpu.step().unwrap();

                assert_eq!(
                    cpu.pc,
                    if taken { 0xC3E7 } else { 0xC211 },
                    "RET opcode={opcode:#04X}, flags={bits:04b}"
                );

                assert_eq!(cpu.sp, if taken { 0xD002 } else { 0xFFFF });

                // RET never erases stack memory.
                assert_eq!(cpu.bus.read_byte(0xD000), Some(0xE7));
                assert_eq!(cpu.bus.read_byte(0xD001), Some(0xC3));

                // All registers and flags must be preserved.
                assert_eq!(cpu.reg.get_pair(u3::new(0)), original_af);
                assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);
                assert_eq!(cpu.reg.flags.z, z);
                assert_eq!(cpu.reg.flags.c, c);
                assert_eq!(cpu.reg.get_reg(u3::new(1)), bits << 4);
            }
        }
    }

    #[test]
    fn test_call_ret_roundtrips() {
        use ux::u3;

        // Each conditional CALL and RET is configured to be taken.
        for (call_op, ret_op, z, c) in [
            (0xCDu8, 0xC9u8, false, false),
            (0xC4, 0xC0, false, false),
            (0xCC, 0xC8, true, false),
            (0xD4, 0xD0, false, false),
            (0xDC, 0xD8, false, true),
        ] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC1A0;
            cpu.sp = 0xD000;

            cpu.reg.flags.z = z;
            cpu.reg.flags.n = true;
            cpu.reg.flags.h = true;
            cpu.reg.flags.c = c;
            cpu.reg.update_flag_reg();

            let original_f = cpu.reg.get_reg(u3::new(1));

            // At 0xC1A0: CALL 0xC300
            // At 0xC1A3: NOP
            // At 0xC300: RET
            for (address, value) in [
                (0xC1A0, call_op),
                (0xC1A1, 0x00),
                (0xC1A2, 0xC3),
                (0xC1A3, 0x00),
                (0xC300, ret_op),
            ] {
                assert_eq!(cpu.bus.write_byte(address, value), Some(()));
            }

            // CALL
            cpu.step().unwrap();

            assert_eq!(cpu.pc, 0xC300);
            assert_eq!(cpu.sp, 0xCFFE);
            assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0xA3));
            assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC1));

            // RET
            cpu.step().unwrap();

            assert_eq!(cpu.pc, 0xC1A3);
            assert_eq!(cpu.sp, 0xD000);
            assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);
            assert_eq!(cpu.reg.flags.z, z);
            assert_eq!(cpu.reg.flags.c, c);

            // Execution must resume after CALL.
            cpu.step().unwrap(); // NOP

            assert_eq!(cpu.pc, 0xC1A4);
            assert_eq!(cpu.sp, 0xD000);
        }
    }

    #[test]
    fn test_call_operand_fetch_failures() {
        use std::io::ErrorKind;

        // Conditional variants are deliberately NOT taken.
        // They must nevertheless fetch both operand bytes.
        for (opcode, z, c) in [
            (0xCDu8, false, false),
            (0xC4, true, false),
            (0xCC, false, false),
            (0xD4, false, true),
            (0xDC, false, false),
        ] {
            for start_pc in [0xFDFFu16, 0xFDFE] {
                let mut cpu = Cpu::default();

                cpu.pc = start_pc;
                cpu.sp = 0xD000;
                cpu.reg.flags.z = z;
                cpu.reg.flags.c = c;
                cpu.reg.update_flag_reg();

                let original_f = cpu.reg.get_reg(ux::u3::new(1));

                assert_eq!(cpu.bus.write_byte(start_pc, opcode), Some(()));

                // At 0xFDFF the FIRST operand read fails.
                // At 0xFDFE the SECOND operand read fails.
                if start_pc == 0xFDFE {
                    assert_eq!(cpu.bus.write_byte(0xFDFF, 0x34), Some(()));
                }

                let error = cpu.step().unwrap_err();

                assert_eq!(
                    error.kind(),
                    ErrorKind::UnexpectedEof,
                    "opcode={opcode:#04X}, PC={start_pc:#06X}"
                );

                // Only successful fetches advance PC.
                assert_eq!(cpu.pc, 0xFE00);
                assert_eq!(cpu.sp, 0xD000);
                assert_eq!(cpu.reg.get_reg(ux::u3::new(1)), original_f);
            }
        }
    }

    #[test]
    fn test_call_ret_stack_memory_errors() {
        use std::io::ErrorKind;
        use ux::u3;

        // All CALL variants configured to be taken.
        for (opcode, z, c) in [
            (0xCDu8, false, false),
            (0xC4, false, false),
            (0xCC, true, false),
            (0xD4, false, false),
            (0xDC, false, true),
        ] {
            for initial_sp in [0x8001u16, 0xC001] {
                let mut cpu = Cpu::default();

                cpu.pc = 0xC1A0;
                cpu.sp = initial_sp;

                cpu.reg.flags.z = z;
                cpu.reg.flags.c = c;
                cpu.reg.update_flag_reg();

                let original_f = cpu.reg.get_reg(u3::new(1));

                assert_eq!(cpu.bus.write_byte(0xC1A0, opcode), Some(()));
                assert_eq!(cpu.bus.write_byte(0xC1A1, 0x34), Some(()));
                assert_eq!(cpu.bus.write_byte(0xC1A2, 0xC3), Some(()));

                let error = cpu.step().unwrap_err();

                assert_eq!(error.kind(), ErrorKind::Unsupported);

                // The CALL destination is not assigned if
                // either stack write fails.
                assert_eq!(cpu.pc, 0xC1A3);
                assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);

                if initial_sp == 0x8001 {
                    // First write fails at unsupported VRAM (0x8000).
                    assert_eq!(cpu.sp, 0x8000);
                } else {
                    // First write at 0xC000 succeeds.
                    // Second write at 0xBFFF fails.
                    assert_eq!(cpu.sp, 0xBFFF);
                    assert_eq!(cpu.bus.read_byte(0xC000), Some(0xC1));
                }
            }
        }

        // All RET variants configured to be taken.
        for (opcode, z, c) in [
            (0xC9u8, false, false),
            (0xC0, false, false),
            (0xC8, true, false),
            (0xD0, false, false),
            (0xD8, false, true),
        ] {
            for initial_sp in [0xFE00u16, 0xFDFF] {
                let mut cpu = Cpu::default();

                cpu.pc = 0xC1A0;
                cpu.sp = initial_sp;

                cpu.reg.flags.z = z;
                cpu.reg.flags.c = c;
                cpu.reg.update_flag_reg();

                let original_f = cpu.reg.get_reg(u3::new(1));

                assert_eq!(cpu.bus.write_byte(0xC1A0, opcode), Some(()));

                if initial_sp == 0xFDFF {
                    // First read succeeds from echo RAM; second fails in OAM.
                    assert_eq!(cpu.bus.write_byte(0xFDFF, 0xA7), Some(()));
                }

                let error = cpu.step().unwrap_err();

                assert_eq!(error.kind(), ErrorKind::Unsupported);

                // PC must not receive a partial return address.
                assert_eq!(cpu.pc, 0xC1A1);
                assert_eq!(cpu.sp, 0xFE00);
                assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);
            }
        }
    }

    #[test]
    fn test_call_ret_boundary_addresses() {
        // The last three readable HRAM addresses are
        // 0xFFFC, 0xFFFD and 0xFFFE.
        //
        // A CALL there has a return address of 0xFFFF.
        let mut cpu = Cpu::default();

        cpu.pc = 0xFFFC;
        cpu.sp = 0xC100;

        for (address, value) in [
            (0xFFFC, 0xCD), // CALL a16
            (0xFFFD, 0x00), // Low byte
            (0xFFFE, 0xC3), // High byte
            (0xC300, 0xC9), // RET
        ] {
            assert_eq!(cpu.bus.write_byte(address, value), Some(()));
        }

        cpu.step().unwrap();

        assert_eq!(cpu.pc, 0xC300);
        assert_eq!(cpu.sp, 0xC0FE);

        // Return address 0xFFFF must be saved intact.
        assert_eq!(cpu.bus.read_byte(0xC0FE), Some(0xFF));
        assert_eq!(cpu.bus.read_byte(0xC0FF), Some(0xFF));

        cpu.step().unwrap();

        assert_eq!(cpu.pc, 0xFFFF);
        assert_eq!(cpu.sp, 0xC100);

        // Also verify RET can load address 0x0000.
        let mut cpu = Cpu::default();

        cpu.pc = 0xC100;
        cpu.sp = 0xD000;

        assert_eq!(cpu.bus.write_byte(0xC100, 0xC9), Some(()));
        assert_eq!(cpu.bus.write_byte(0xD000, 0x00), Some(()));
        assert_eq!(cpu.bus.write_byte(0xD001, 0x00), Some(()));

        cpu.step().unwrap();

        assert_eq!(cpu.pc, 0x0000);
        assert_eq!(cpu.sp, 0xD002);
    }

    fn jp_should_jump(opcode: u8, z: bool, c: bool) -> bool {
        match opcode {
            0xC3 => true, // JP a16
            0xC2 => !z,   // JP NZ
            0xCA => z,    // JP Z
            0xD2 => !c,   // JP NC
            0xDA => c,    // JP C
            _ => panic!("Unexpected JP opcode: {opcode:#04X}"),
        }
    }

    #[test]
    fn test_jp_immediate_all_conditions() {
        use ux::u3;

        for opcode in [0xC3u8, 0xC2, 0xCA, 0xD2, 0xDA] {
            for bits in 0u8..16 {
                for destination in [0x0000u16, 0x0001, 0x12AB, 0xC37A, 0xFFFE, 0xFFFF] {
                    let mut cpu = Cpu::default();

                    cpu.pc = 0xC1A0;
                    cpu.sp = 0xD000;

                    cpu.reg.set_reg(u3::new(0), 0xA5);
                    cpu.reg.set_pair(u3::new(2), 0x1234);
                    cpu.reg.set_pair(u3::new(4), 0x5678);
                    cpu.reg.set_pair(u3::new(6), 0x9ABC);

                    let z = bits & 0b1000 != 0;
                    let c = bits & 0b0001 != 0;

                    cpu.reg.flags.z = z;
                    cpu.reg.flags.n = bits & 0b0100 != 0;
                    cpu.reg.flags.h = bits & 0b0010 != 0;
                    cpu.reg.flags.c = c;
                    cpu.reg.update_flag_reg();

                    // Three-byte JP instruction.
                    assert_eq!(cpu.bus.write_byte(0xC1A0, opcode), Some(()));
                    assert_eq!(cpu.bus.write_byte(0xC1A1, destination as u8), Some(()));
                    assert_eq!(
                        cpu.bus.write_byte(0xC1A2, (destination >> 8) as u8),
                        Some(())
                    );

                    // Guard against accidental stack writes.
                    assert_eq!(cpu.bus.write_byte(0xCFFE, 0x55), Some(()));
                    assert_eq!(cpu.bus.write_byte(0xCFFF, 0xAA), Some(()));

                    let taken = jp_should_jump(opcode, z, c);

                    cpu.step().unwrap();

                    assert_eq!(
                        cpu.pc,
                        if taken { destination } else { 0xC1A3 },
                        "JP opcode={opcode:#04X}, \
                         flags={bits:04b}, \
                         destination={destination:#06X}"
                    );

                    // JP never changes the stack.
                    assert_eq!(cpu.sp, 0xD000);
                    assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x55));
                    assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xAA));

                    // All registers and flags are preserved.
                    assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
                    assert_eq!(cpu.reg.get_reg(u3::new(1)), bits << 4);
                    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                    assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);

                    assert_eq!(cpu.reg.flags.z, z);
                    assert_eq!(cpu.reg.flags.n, bits & 0b0100 != 0);
                    assert_eq!(cpu.reg.flags.h, bits & 0b0010 != 0);
                    assert_eq!(cpu.reg.flags.c, c);
                }
            }
        }
    }

    #[test]
    fn test_jp_hl_all_targets_and_flags() {
        use ux::u3;

        for target in [0x0000u16, 0x1234, 0x8000, 0xC123, 0xFFFE, 0xFFFF] {
            for bits in 0u8..16 {
                let mut cpu = Cpu::default();

                cpu.pc = 0xC200;
                cpu.sp = 0xD000;

                cpu.reg.set_reg(u3::new(0), 0xA5);
                cpu.reg.set_pair(u3::new(2), 0x1122);
                cpu.reg.set_pair(u3::new(4), 0x3344);
                cpu.reg.set_pair(u3::new(6), target);

                cpu.reg.flags.z = bits & 0b1000 != 0;
                cpu.reg.flags.n = bits & 0b0100 != 0;
                cpu.reg.flags.h = bits & 0b0010 != 0;
                cpu.reg.flags.c = bits & 0b0001 != 0;
                cpu.reg.update_flag_reg();

                assert_eq!(cpu.bus.write_byte(0xC200, 0xE9), Some(()));

                cpu.step().unwrap();

                // JP HL copies HL directly into PC.
                // It must not read memory at address HL.
                assert_eq!(cpu.pc, target);

                assert_eq!(cpu.sp, 0xD000);
                assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
                assert_eq!(cpu.reg.get_reg(u3::new(1)), bits << 4);
                assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1122);
                assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x3344);
                assert_eq!(cpu.reg.get_pair(u3::new(6)), target);
            }
        }
    }

    #[test]
    fn test_jp_operand_fetch_errors() {
        use std::io::ErrorKind;
        use ux::u3;

        // Conditional JPs are configured NOT to jump.
        // Even then, both operands must be fetched.
        for (opcode, z, c) in [
            (0xC3u8, false, false),
            (0xC2, true, false),
            (0xCA, false, false),
            (0xD2, false, true),
            (0xDA, false, false),
        ] {
            for start_pc in [0xFDFFu16, 0xFDFE] {
                let mut cpu = Cpu::default();

                cpu.pc = start_pc;
                cpu.sp = 0xD000;
                cpu.reg.set_reg(u3::new(0), 0xA5);

                cpu.reg.flags.z = z;
                cpu.reg.flags.c = c;
                cpu.reg.update_flag_reg();

                let original_f = cpu.reg.get_reg(u3::new(1));

                assert_eq!(cpu.bus.write_byte(start_pc, opcode), Some(()));

                if start_pc == 0xFDFE {
                    // First operand can be fetched from echo RAM.
                    // Second operand at 0xFE00 cannot.
                    assert_eq!(cpu.bus.write_byte(0xFDFF, 0x34), Some(()));
                }

                let error = cpu.step().unwrap_err();

                assert_eq!(
                    error.kind(),
                    ErrorKind::UnexpectedEof,
                    "opcode={opcode:#04X}, start={start_pc:#06X}"
                );

                // Failed fetch does not advance PC.
                assert_eq!(cpu.pc, 0xFE00);
                assert_eq!(cpu.sp, 0xD000);
                assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
                assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);
            }
        }
    }

    #[test]
    fn test_jp_at_hram_boundary() {
        // Final three readable HRAM bytes:
        // 0xFFFC, 0xFFFD, 0xFFFE.
        //
        // Verify taken and untaken jumps.
        for (opcode, z, destination, expected_pc) in [
            (0xC3u8, false, 0x0000u16, 0x0000u16),
            (0xC3, false, 0xFFFF, 0xFFFF),
            (0xCA, false, 0x1234, 0xFFFF),
            (0xCA, true, 0xC300, 0xC300),
        ] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xFFFC;
            cpu.sp = 0xD000;
            cpu.reg.flags.z = z;
            cpu.reg.update_flag_reg();

            assert_eq!(cpu.bus.write_byte(0xFFFC, opcode), Some(()));
            assert_eq!(cpu.bus.write_byte(0xFFFD, destination as u8), Some(()));
            assert_eq!(
                cpu.bus.write_byte(0xFFFE, (destination >> 8) as u8),
                Some(())
            );

            cpu.step().unwrap();

            assert_eq!(cpu.pc, expected_pc, "opcode={opcode:#04X}, Z={z}");
            assert_eq!(cpu.sp, 0xD000);
            assert_eq!(cpu.reg.flags.z, z);
        }
    }

    #[test]
    fn test_jp_continues_at_destination() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC100;
        cpu.sp = 0xD000;

        // JP 0xC300
        for (address, value) in [
            (0xC100, 0xC3),
            (0xC101, 0x00),
            (0xC102, 0xC3),
            (0xC103, 0x00), // NOP after JP (must be skipped)
            (0xC300, 0x00), // NOP at destination
        ] {
            assert_eq!(cpu.bus.write_byte(address, value), Some(()));
        }

        cpu.step().unwrap();
        assert_eq!(cpu.pc, 0xC300);

        cpu.step().unwrap();
        assert_eq!(cpu.pc, 0xC301);

        assert_eq!(cpu.sp, 0xD000);
    }

    #[test]
    fn test_rst_all_vectors() {
        use ux::u3;

        let instructions: [(u8, u16); 8] = [
            (0xC7, 0x0000),
            (0xCF, 0x0008),
            (0xD7, 0x0010),
            (0xDF, 0x0018),
            (0xE7, 0x0020),
            (0xEF, 0x0028),
            (0xF7, 0x0030),
            (0xFF, 0x0038),
        ];

        for (opcode, expected_destination) in instructions {
            for flags in 0u8..16 {
                for start_pc in [0xC1ABu16, 0xC2FE, 0xFFFE] {
                    let mut cpu = Cpu::default();

                    cpu.pc = start_pc;
                    cpu.sp = 0xD000;

                    cpu.reg.set_reg(u3::new(0), 0xA5);
                    cpu.reg.set_pair(u3::new(2), 0x1234);
                    cpu.reg.set_pair(u3::new(4), 0x5678);
                    cpu.reg.set_pair(u3::new(6), 0x9ABC);

                    cpu.reg.flags.z = flags & 0b1000 != 0;
                    cpu.reg.flags.n = flags & 0b0100 != 0;
                    cpu.reg.flags.h = flags & 0b0010 != 0;
                    cpu.reg.flags.c = flags & 0b0001 != 0;
                    cpu.reg.update_flag_reg();

                    let original_af = cpu.reg.get_pair(u3::new(0));

                    let return_address = start_pc.wrapping_add(1);

                    assert_eq!(cpu.bus.write_byte(start_pc, opcode), Some(()));

                    cpu.step().unwrap();

                    assert_eq!(cpu.pc, expected_destination, "RST opcode={opcode:#04X}");

                    assert_eq!(cpu.sp, 0xCFFE);

                    // Low return-address byte at lower address.
                    assert_eq!(cpu.bus.read_byte(0xCFFE), Some(return_address as u8));

                    // High return-address byte at higher address.
                    assert_eq!(cpu.bus.read_byte(0xCFFF), Some((return_address >> 8) as u8));

                    // Registers and flags are preserved.
                    assert_eq!(cpu.reg.get_pair(u3::new(0)), original_af);
                    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                    assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);

                    assert_eq!(cpu.reg.get_reg(u3::new(1)), flags << 4);

                    assert_eq!(cpu.reg.flags.z, flags & 0b1000 != 0);
                    assert_eq!(cpu.reg.flags.n, flags & 0b0100 != 0);
                    assert_eq!(cpu.reg.flags.h, flags & 0b0010 != 0);
                    assert_eq!(cpu.reg.flags.c, flags & 0b0001 != 0);
                }
            }
        }
    }

    #[test]
    fn test_rst_ret_roundtrip() {
        for opcode in [0xC7u8, 0xCF, 0xD7, 0xDF, 0xE7, 0xEF, 0xF7, 0xFF] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC1AB;
            cpu.sp = 0xD000;

            // RST instruction.
            assert_eq!(cpu.bus.write_byte(0xC1AB, opcode), Some(()));

            // RET in writable memory.
            assert_eq!(cpu.bus.write_byte(0xC300, 0xC9), Some(()));

            cpu.step().unwrap();

            assert_eq!(cpu.pc, (opcode & 0x38) as u16);
            assert_eq!(cpu.sp, 0xCFFE);

            // Simulate the RST routine reaching RET.
            cpu.pc = 0xC300;

            cpu.step().unwrap();

            // Execution resumes immediately after RST.
            assert_eq!(cpu.pc, 0xC1AC);
            assert_eq!(cpu.sp, 0xD000);
        }
    }

    #[test]
    fn test_rst_first_write_failure() {
        use std::io::ErrorKind;

        for opcode in [0xC7u8, 0xCF, 0xD7, 0xDF, 0xE7, 0xEF, 0xF7, 0xFF] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC1AB;
            cpu.sp = 0x8001;

            cpu.reg.flags.z = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            assert_eq!(cpu.bus.write_byte(0xC1AB, opcode), Some(()));

            let error = cpu.step().unwrap_err();

            assert_eq!(error.kind(), ErrorKind::Unsupported);

            // Opcode was fetched, but no jump occurred.
            assert_eq!(cpu.pc, 0xC1AC);

            // SP was decremented before the failed write.
            assert_eq!(cpu.sp, 0x8000);

            // Flags must remain unchanged.
            assert!(cpu.reg.flags.z);
            assert!(cpu.reg.flags.c);
        }
    }

    #[test]
    fn test_rst_second_write_failure() {
        use std::io::ErrorKind;

        for opcode in [0xC7u8, 0xCF, 0xD7, 0xDF, 0xE7, 0xEF, 0xF7, 0xFF] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC1AB;
            cpu.sp = 0xC001;

            assert_eq!(cpu.bus.write_byte(0xC1AB, opcode), Some(()));

            let error = cpu.step().unwrap_err();

            assert_eq!(error.kind(), ErrorKind::Unsupported);

            // Both decrements happened.
            assert_eq!(cpu.sp, 0xBFFF);

            // PC is still the return address,
            // not the RST destination.
            assert_eq!(cpu.pc, 0xC1AC);

            // First write succeeded: high byte of 0xC1AC.
            assert_eq!(cpu.bus.read_byte(0xC000), Some(0xC1));
        }
    }

    fn expected_immediate_alu(opcode: u8, a: u8, operand: u8, carry_in: bool) -> (u8, u8) {
        let (result_a, zero, subtract, half_carry, carry) = match opcode {
            // ADD / ADC
            0xC6 | 0xCE => {
                let carry_value = if opcode == 0xCE && carry_in { 1u16 } else { 0 };

                let sum = a as u16 + operand as u16 + carry_value;
                let result = sum as u8;

                (
                    result,
                    result == 0,
                    false,
                    (a as u16 & 0x0F) + (operand as u16 & 0x0F) + carry_value > 0x0F,
                    sum > 0xFF,
                )
            }

            // SUB / SBC / CP
            0xD6 | 0xDE | 0xFE => {
                let carry_value = if opcode == 0xDE && carry_in { 1u16 } else { 0 };

                let rhs = operand as u16 + carry_value;
                let difference = (a as u16).wrapping_sub(rhs) as u8;

                (
                    if opcode == 0xFE { a } else { difference },
                    difference == 0,
                    true,
                    (a as u16 & 0x0F) < (operand as u16 & 0x0F) + carry_value,
                    (a as u16) < rhs,
                )
            }

            // AND
            0xE6 => {
                let result = a & operand;
                (result, result == 0, false, true, false)
            }

            // XOR
            0xEE => {
                let result = a ^ operand;
                (result, result == 0, false, false, false)
            }

            // OR
            0xF6 => {
                let result = a | operand;
                (result, result == 0, false, false, false)
            }

            _ => panic!("Unexpected opcode {opcode:#04X}"),
        };

        let expected_f = (if zero { 0x80 } else { 0 })
            | (if subtract { 0x40 } else { 0 })
            | (if half_carry { 0x20 } else { 0 })
            | (if carry { 0x10 } else { 0 });

        (result_a, expected_f)
    }

    #[test]
    fn test_immediate_alu_exhaustive() {
        use ux::u3;

        let opcodes = [
            0xC6u8, // ADD
            0xCE,   // ADC
            0xD6,   // SUB
            0xDE,   // SBC
            0xE6,   // AND
            0xEE,   // XOR
            0xF6,   // OR
            0xFE,   // CP
        ];

        for opcode in opcodes {
            let mut cpu = Cpu::default();

            cpu.sp = 0xD000;
            cpu.reg.set_pair(u3::new(2), 0x1234);
            cpu.reg.set_pair(u3::new(4), 0x5678);
            cpu.reg.set_pair(u3::new(6), 0x9ABC);

            assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));

            // Sentinel memory location.
            assert_eq!(cpu.bus.write_byte(0xC210, 0xA5), Some(()));

            for a in 0u8..=255 {
                for operand in 0u8..=255 {
                    assert_eq!(cpu.bus.write_byte(0xC101, operand), Some(()));

                    for carry_in in [false, true] {
                        cpu.pc = 0xC100;
                        cpu.reg.set_reg(u3::new(0), a);

                        // Vary the other initial flags as well.
                        cpu.reg.flags.z = a & 0x80 != 0;
                        cpu.reg.flags.n = operand & 0x40 != 0;
                        cpu.reg.flags.h = (a ^ operand) & 0x20 != 0;
                        cpu.reg.flags.c = carry_in;
                        cpu.reg.update_flag_reg();

                        let (expected_a, expected_f) =
                            expected_immediate_alu(opcode, a, operand, carry_in);

                        cpu.step().unwrap_or_else(|error| {
                            panic!(
                                "Execution failed: \
                                 opcode={opcode:#04X}, \
                                 A={a:#04X}, \
                                 operand={operand:#04X}, \
                                 carry={carry_in}: {error}"
                            )
                        });

                        assert_eq!(
                            cpu.reg.get_reg(u3::new(0)),
                            expected_a,
                            "Wrong A: opcode={opcode:#04X}, \
                             A={a:#04X}, operand={operand:#04X}, \
                             carry={carry_in}"
                        );

                        assert_eq!(
                            cpu.reg.get_reg(u3::new(1)),
                            expected_f,
                            "Wrong F: opcode={opcode:#04X}, \
                             A={a:#04X}, operand={operand:#04X}, \
                             carry={carry_in}"
                        );

                        // Boolean flags must agree with F.
                        assert_eq!(cpu.reg.flags.z, expected_f & 0x80 != 0);
                        assert_eq!(cpu.reg.flags.n, expected_f & 0x40 != 0);
                        assert_eq!(cpu.reg.flags.h, expected_f & 0x20 != 0);
                        assert_eq!(cpu.reg.flags.c, expected_f & 0x10 != 0);

                        // All instructions consume two bytes.
                        assert_eq!(cpu.pc, 0xC102);

                        // Unrelated CPU state is unchanged.
                        assert_eq!(cpu.sp, 0xD000);
                        assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                        assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                        assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);

                        assert_eq!(cpu.bus.read_byte(0xC210), Some(0xA5));
                    }
                }
            }
        }
    }

    #[test]
    fn test_immediate_alu_initial_flags() {
        use ux::u3;

        let samples = [
            (0x00u8, 0x00u8),
            (0x0F, 0x01),
            (0xFF, 0x01),
            (0x80, 0x80),
            (0x55, 0xAA),
            (0x10, 0x01),
            (0x99, 0x01),
        ];

        for opcode in [0xC6u8, 0xCE, 0xD6, 0xDE, 0xE6, 0xEE, 0xF6, 0xFE] {
            for (a, operand) in samples {
                for bits in 0u8..16 {
                    let mut cpu = Cpu::default();
                    cpu.pc = 0xC100;

                    cpu.reg.set_reg(u3::new(0), a);

                    cpu.reg.flags.z = bits & 0b1000 != 0;
                    cpu.reg.flags.n = bits & 0b0100 != 0;
                    cpu.reg.flags.h = bits & 0b0010 != 0;
                    cpu.reg.flags.c = bits & 0b0001 != 0;
                    cpu.reg.update_flag_reg();

                    assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));
                    assert_eq!(cpu.bus.write_byte(0xC101, operand), Some(()));

                    let (expected_a, expected_f) =
                        expected_immediate_alu(opcode, a, operand, cpu.reg.flags.c);

                    cpu.step().unwrap();

                    assert_eq!(cpu.reg.get_reg(u3::new(0)), expected_a);
                    assert_eq!(
                        cpu.reg.get_reg(u3::new(1)),
                        expected_f,
                        "opcode={opcode:#04X}, \
                         A={a:#04X}, operand={operand:#04X}, \
                         initial flags={bits:04b}"
                    );
                }
            }
        }
    }

    #[test]
    fn test_immediate_alu_sequence() {
        use ux::u3;

        let mut cpu = Cpu::default();

        cpu.pc = 0xC100;
        cpu.reg.set_reg(u3::new(0), 0xFF);

        // ADD 1  -> A=0x00, F=0xB0
        // ADC 0  -> A=0x01, F=0x00
        // SBC 1  -> A=0x00, F=0xC0
        // CP 1   -> A=0x00, F=0x70
        let program = [0xC6u8, 0x01, 0xCE, 0x00, 0xDE, 0x01, 0xFE, 0x01];

        for (i, opcode) in program.into_iter().enumerate() {
            assert_eq!(cpu.bus.write_byte(0xC100 + i as u16, opcode), Some(()));
        }

        let expected = [(0x00u8, 0xB0u8), (0x01, 0x00), (0x00, 0xC0), (0x00, 0x70)];

        for (i, (expected_a, expected_f)) in expected.into_iter().enumerate() {
            cpu.step().unwrap();

            assert_eq!(
                cpu.reg.get_reg(u3::new(0)),
                expected_a,
                "Wrong A after instruction {i}"
            );
            assert_eq!(
                cpu.reg.get_reg(u3::new(1)),
                expected_f,
                "Wrong F after instruction {i}"
            );
            assert_eq!(cpu.pc, 0xC102 + (i as u16 * 2));
        }
    }

    #[test]
    fn test_immediate_alu_fetch_errors() {
        use std::io::ErrorKind;
        use ux::u3;

        for opcode in [0xC6u8, 0xCE, 0xD6, 0xDE, 0xE6, 0xEE, 0xF6, 0xFE] {
            let mut cpu = Cpu::default();

            // Opcode is readable at 0xFDFF,
            // operand is inaccessible at 0xFE00.
            cpu.pc = 0xFDFF;
            cpu.sp = 0xD000;

            cpu.reg.set_reg(u3::new(0), 0xA5);
            cpu.reg.set_pair(u3::new(2), 0x1234);

            cpu.reg.flags.z = true;
            cpu.reg.flags.n = false;
            cpu.reg.flags.h = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let original_a = cpu.reg.get_reg(u3::new(0));
            let original_f = cpu.reg.get_reg(u3::new(1));

            assert_eq!(cpu.bus.write_byte(0xFDFF, opcode), Some(()));

            let error = cpu.step().unwrap_err();

            assert_eq!(
                error.kind(),
                ErrorKind::UnexpectedEof,
                "Wrong error for opcode {opcode:#04X}"
            );

            // Opcode fetch succeeds; operand fetch fails.
            assert_eq!(cpu.pc, 0xFE00);

            // CPU state must remain unchanged.
            assert_eq!(cpu.sp, 0xD000);
            assert_eq!(cpu.reg.get_reg(u3::new(0)), original_a);
            assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);
            assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
        }
    }

    #[test]
    fn test_ld_a16_sp() {
        use ux::u3;

        for sp in [0x0000u16, 0x1234, 0xABCD, 0xFFFE, 0xFFFF] {
            for destination in [0xC200u16, 0xD000, 0xFFFD] {
                for flags in 0u8..16 {
                    let mut cpu = Cpu::default();

                    cpu.pc = 0xC100;
                    cpu.sp = sp;

                    cpu.reg.set_reg(u3::new(0), 0xA5);
                    cpu.reg.set_pair(u3::new(2), 0x1234);
                    cpu.reg.set_pair(u3::new(4), 0x5678);
                    cpu.reg.set_pair(u3::new(6), 0x9ABC);

                    cpu.reg.flags.z = flags & 0b1000 != 0;
                    cpu.reg.flags.n = flags & 0b0100 != 0;
                    cpu.reg.flags.h = flags & 0b0010 != 0;
                    cpu.reg.flags.c = flags & 0b0001 != 0;
                    cpu.reg.update_flag_reg();

                    assert_eq!(cpu.bus.write_byte(0xC100, 0x08), Some(()));
                    assert_eq!(cpu.bus.write_byte(0xC101, destination as u8), Some(()));
                    assert_eq!(
                        cpu.bus.write_byte(0xC102, (destination >> 8) as u8),
                        Some(())
                    );

                    cpu.step().unwrap();

                    assert_eq!(cpu.pc, 0xC103);
                    assert_eq!(cpu.sp, sp);

                    // Little-endian: low byte first.
                    assert_eq!(cpu.bus.read_byte(destination), Some(sp as u8));
                    assert_eq!(
                        cpu.bus.read_byte(destination.wrapping_add(1)),
                        Some((sp >> 8) as u8)
                    );

                    // All registers and flags are preserved.
                    assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
                    assert_eq!(cpu.reg.get_reg(u3::new(1)), flags << 4);
                    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                    assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);

                    assert_eq!(cpu.reg.flags.z, flags & 0b1000 != 0);
                    assert_eq!(cpu.reg.flags.n, flags & 0b0100 != 0);
                    assert_eq!(cpu.reg.flags.h, flags & 0b0010 != 0);
                    assert_eq!(cpu.reg.flags.c, flags & 0b0001 != 0);
                }
            }
        }
    }

    #[test]
    fn test_sp_signed_offset_operations() {
        use ux::u3;

        let sp_values: [u16; 21] = [
            0x0000, 0x0001, 0x0007, 0x000F, 0x0010, 0x007F, 0x0080, 0x00F0, 0x00FE, 0x00FF, 0x0100,
            0x10FF, 0x12F0, 0x12FF, 0x1234, 0x8000, 0x800F, 0xFF00, 0xFFF0, 0xFFFE, 0xFFFF,
        ];

        for opcode in [0xE8u8, 0xF8] {
            // Reuse the CPU to keep the exhaustive test fast.
            let mut cpu = Cpu::default();

            assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));

            cpu.reg.set_reg(u3::new(0), 0xA5);
            cpu.reg.set_pair(u3::new(2), 0x1234);
            cpu.reg.set_pair(u3::new(4), 0x5678);

            for sp in sp_values {
                for immediate in 0u8..=255 {
                    assert_eq!(cpu.bus.write_byte(0xC101, immediate), Some(()));

                    // Independent reference: signed arithmetic in i32.
                    let signed_offset = i32::from(immediate as i8);
                    let expected_result = (i32::from(sp) + signed_offset).rem_euclid(65536) as u16;

                    // Flags use the raw unsigned immediate byte.
                    let low_nibble_sum = u16::from((sp & 0x0F) as u8) + u16::from(immediate & 0x0F);

                    let low_byte_sum = u16::from(sp as u8) + u16::from(immediate);

                    let expected_h = low_nibble_sum > 0x0F;
                    let expected_c = low_byte_sum > 0xFF;

                    let expected_f = (if expected_h { 0x20u8 } else { 0 })
                        | (if expected_c { 0x10u8 } else { 0 });

                    for flags in 0u8..16 {
                        cpu.pc = 0xC100;
                        cpu.sp = sp;

                        // Reset HL before each instruction.
                        cpu.reg.set_pair(u3::new(6), 0x9ABC);

                        cpu.reg.flags.z = flags & 0b1000 != 0;
                        cpu.reg.flags.n = flags & 0b0100 != 0;
                        cpu.reg.flags.h = flags & 0b0010 != 0;
                        cpu.reg.flags.c = flags & 0b0001 != 0;
                        cpu.reg.update_flag_reg();

                        cpu.step().unwrap_or_else(|error| {
                            panic!(
                                "Failed opcode={opcode:#04X}, \
                                 SP={sp:#06X}, e8={immediate:#04X}, \
                                 flags={flags:04b}: {error}"
                            )
                        });

                        if opcode == 0xE8 {
                            // ADD SP,e8 updates SP, not HL.
                            assert_eq!(
                                cpu.sp, expected_result,
                                "ADD SP,e8: SP={sp:#06X}, e8={immediate:#04X}"
                            );
                            assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);
                        } else {
                            // LD HL,SP+e8 updates HL, not SP.
                            assert_eq!(cpu.sp, sp);
                            assert_eq!(
                                cpu.reg.get_pair(u3::new(6)),
                                expected_result,
                                "LD HL,SP+e8: SP={sp:#06X}, e8={immediate:#04X}"
                            );
                        }

                        assert_eq!(
                            cpu.reg.get_reg(u3::new(1)),
                            expected_f,
                            "Wrong F: opcode={opcode:#04X}, \
                             SP={sp:#06X}, e8={immediate:#04X}, \
                             initial flags={flags:04b}"
                        );

                        // Boolean flags must match F.
                        assert!(!cpu.reg.flags.z);
                        assert!(!cpu.reg.flags.n);
                        assert_eq!(cpu.reg.flags.h, expected_h);
                        assert_eq!(cpu.reg.flags.c, expected_c);

                        // Instruction length: 2 bytes.
                        assert_eq!(cpu.pc, 0xC102);

                        // Unrelated registers stay unchanged.
                        assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
                        assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                        assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                    }
                }
            }
        }
    }

    #[test]
    fn test_ld_sp_hl() {
        use ux::u3;

        for hl in [0x0000u16, 0x0001, 0x00FF, 0x1234, 0xC123, 0xFFFE, 0xFFFF] {
            for flags in 0u8..16 {
                for start_pc in [0xC100u16, 0xFFFE] {
                    let mut cpu = Cpu::default();

                    cpu.pc = start_pc;
                    cpu.sp = 0xD000;

                    cpu.reg.set_reg(u3::new(0), 0xA5);
                    cpu.reg.set_pair(u3::new(2), 0x1234);
                    cpu.reg.set_pair(u3::new(4), 0x5678);
                    cpu.reg.set_pair(u3::new(6), hl);

                    cpu.reg.flags.z = flags & 0b1000 != 0;
                    cpu.reg.flags.n = flags & 0b0100 != 0;
                    cpu.reg.flags.h = flags & 0b0010 != 0;
                    cpu.reg.flags.c = flags & 0b0001 != 0;
                    cpu.reg.update_flag_reg();

                    assert_eq!(cpu.bus.write_byte(start_pc, 0xF9), Some(()));

                    cpu.step().unwrap();

                    assert_eq!(cpu.sp, hl);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), hl);

                    // One-byte instruction.
                    assert_eq!(cpu.pc, start_pc.wrapping_add(1));

                    // Flags and other registers remain unchanged.
                    assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
                    assert_eq!(cpu.reg.get_reg(u3::new(1)), flags << 4);
                    assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                    assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                }
            }
        }
    }

    #[test]
    fn test_sp_instruction_fetch_errors() {
        use std::io::ErrorKind;
        use ux::u3;

        // (opcode, start PC)
        // LD (a16),SP needs two operand bytes.
        // E8 and F8 need one operand byte.
        let cases = [
            (0x08u8, 0xFDFFu16), // First operand fails
            (0x08, 0xFDFE),      // Second operand fails
            (0xE8, 0xFDFF),      // Signed offset fails
            (0xF8, 0xFDFF),      // Signed offset fails
        ];

        for (opcode, start_pc) in cases {
            let mut cpu = Cpu::default();

            cpu.pc = start_pc;
            cpu.sp = 0x12FF;

            cpu.reg.set_reg(u3::new(0), 0xA5);
            cpu.reg.set_pair(u3::new(6), 0xC123);

            cpu.reg.flags.z = true;
            cpu.reg.flags.n = true;
            cpu.reg.flags.h = false;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let original_f = cpu.reg.get_reg(u3::new(1));

            assert_eq!(cpu.bus.write_byte(start_pc, opcode), Some(()));

            if start_pc == 0xFDFE {
                // Low address byte succeeds in echo RAM;
                // high byte at 0xFE00 fails.
                assert_eq!(cpu.bus.write_byte(0xFDFF, 0x34), Some(()));
            }

            let error = cpu.step().unwrap_err();

            assert_eq!(
                error.kind(),
                ErrorKind::UnexpectedEof,
                "opcode={opcode:#04X}, start_pc={start_pc:#06X}"
            );

            assert_eq!(cpu.pc, 0xFE00);
            assert_eq!(cpu.sp, 0x12FF);
            assert_eq!(cpu.reg.get_pair(u3::new(6)), 0xC123);
            assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
            assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);

            assert!(cpu.reg.flags.z);
            assert!(cpu.reg.flags.n);
            assert!(!cpu.reg.flags.h);
            assert!(cpu.reg.flags.c);
        }
    }

    #[test]
    fn test_ld_a16_sp_memory_errors() {
        use std::io::ErrorKind;
        use ux::u3;

        for destination in [0x8000u16, 0xFDFF, 0xFF00] {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC100;
            cpu.sp = 0xABCD;

            cpu.reg.set_pair(u3::new(6), 0x1234);

            cpu.reg.flags.z = true;
            cpu.reg.flags.n = false;
            cpu.reg.flags.h = true;
            cpu.reg.flags.c = true;
            cpu.reg.update_flag_reg();

            let original_f = cpu.reg.get_reg(u3::new(1));

            for (address, value) in [
                (0xC100, 0x08),
                (0xC101, destination as u8),
                (0xC102, (destination >> 8) as u8),
            ] {
                assert_eq!(cpu.bus.write_byte(address, value), Some(()));
            }

            if destination == 0xFDFF {
                assert_eq!(cpu.bus.write_byte(0xFDFF, 0x77), Some(()));
            }

            let error = cpu.step().unwrap_err();

            assert_eq!(
                error.kind(),
                ErrorKind::Unsupported,
                "destination={destination:#06X}"
            );

            // The instruction and both address bytes
            // were successfully fetched.
            assert_eq!(cpu.pc, 0xC103);

            // Neither SP nor flags should change.
            assert_eq!(cpu.sp, 0xABCD);
            assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x1234);
            assert_eq!(cpu.reg.get_reg(u3::new(1)), original_f);

            if destination == 0xFDFF {
                // First write succeeds in echo RAM at 0xFDFF.
                // Second write fails in OAM at 0xFE00.
                assert_eq!(cpu.bus.read_byte(0xFDFF), Some(0xCD));
            }
        }
    }

    #[test]
    fn test_sp_signed_offset_hram_boundary() {
        use ux::u3;

        for opcode in [0xE8u8, 0xF8] {
            for (sp, immediate, expected_result) in [
                (0x0000u16, 0xFFu8, 0xFFFFu16),
                (0x0000, 0x80, 0xFF80),
                (0xFFFF, 0x01, 0x0000),
                (0xFFF0, 0xFE, 0xFFEE),
            ] {
                let mut cpu = Cpu::default();

                cpu.pc = 0xFFFD;
                cpu.sp = sp;
                cpu.reg.set_pair(u3::new(6), 0x1234);

                assert_eq!(cpu.bus.write_byte(0xFFFD, opcode), Some(()));
                assert_eq!(cpu.bus.write_byte(0xFFFE, immediate), Some(()));

                cpu.step().unwrap();

                assert_eq!(cpu.pc, 0xFFFF);

                if opcode == 0xE8 {
                    assert_eq!(cpu.sp, expected_result);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x1234);
                } else {
                    assert_eq!(cpu.sp, sp);
                    assert_eq!(cpu.reg.get_pair(u3::new(6)), expected_result);
                }
            }
        }
    }

    fn set_transfer_test_flags(cpu: &mut Cpu, bits: u8) {
        cpu.reg.flags.z = bits & 0b1000 != 0;
        cpu.reg.flags.n = bits & 0b0100 != 0;
        cpu.reg.flags.h = bits & 0b0010 != 0;
        cpu.reg.flags.c = bits & 0b0001 != 0;
        cpu.reg.update_flag_reg();
    }

    fn assert_transfer_test_flags(cpu: &Cpu, bits: u8) {
        use ux::u3;

        assert_eq!(cpu.reg.get_reg(u3::new(1)), bits << 4);
        assert_eq!(cpu.reg.flags.z, bits & 0b1000 != 0);
        assert_eq!(cpu.reg.flags.n, bits & 0b0100 != 0);
        assert_eq!(cpu.reg.flags.h, bits & 0b0010 != 0);
        assert_eq!(cpu.reg.flags.c, bits & 0b0001 != 0);
    }

    #[test]
    fn test_ldh_immediate_transfers() {
        use ux::u3;

        for opcode in [0xE0u8, 0xF0] {
            let mut cpu = Cpu::default();

            cpu.sp = 0xD000;
            cpu.reg.set_pair(u3::new(2), 0x1234);
            cpu.reg.set_pair(u3::new(4), 0x5678);
            cpu.reg.set_pair(u3::new(6), 0x9ABC);

            assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));

            for offset in 0x80u8..=0xFE {
                for value in [0x00u8, 0x42, 0x80, 0xFF] {
                    for flags in 0u8..16 {
                        cpu.pc = 0xC100;

                        let address = 0xFF00u16 + offset as u16;

                        let initial_a = if opcode == 0xE0 { value } else { 0x5A };

                        cpu.reg.set_reg(u3::new(0), initial_a);
                        set_transfer_test_flags(&mut cpu, flags);

                        assert_eq!(cpu.bus.write_byte(0xC101, offset), Some(()));

                        // Initialize target memory.
                        assert_eq!(
                            cpu.bus
                                .write_byte(address, if opcode == 0xE0 { 0x33 } else { value }),
                            Some(())
                        );

                        cpu.step().unwrap();

                        assert_eq!(
                            cpu.reg.get_reg(u3::new(0)),
                            value,
                            "opcode={opcode:#04X}, offset={offset:#04X}"
                        );

                        assert_eq!(cpu.bus.read_byte(address), Some(value));

                        assert_eq!(cpu.pc, 0xC102);
                        assert_eq!(cpu.sp, 0xD000);

                        assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                        assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                        assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);

                        assert_transfer_test_flags(&cpu, flags);
                    }
                }
            }
        }
    }

    #[test]
    fn test_ldh_register_c_transfers() {
        use ux::u3;

        for opcode in [0xE2u8, 0xF2] {
            let mut cpu = Cpu::default();

            cpu.sp = 0xD000;
            cpu.reg.set_pair(u3::new(4), 0x5678);
            cpu.reg.set_pair(u3::new(6), 0x9ABC);

            assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));

            for offset in 0x80u8..=0xFE {
                for value in [0x00u8, 0x42, 0xFF] {
                    for flags in 0u8..16 {
                        cpu.pc = 0xC100;

                        cpu.reg.set_reg(u3::new(2), 0x12); // B
                        cpu.reg.set_reg(u3::new(3), offset); // C
                        cpu.reg
                            .set_reg(u3::new(0), if opcode == 0xE2 { value } else { 0x5A });

                        set_transfer_test_flags(&mut cpu, flags);

                        let address = 0xFF00u16 + offset as u16;

                        assert_eq!(
                            cpu.bus
                                .write_byte(address, if opcode == 0xE2 { 0x33 } else { value }),
                            Some(())
                        );

                        cpu.step().unwrap();

                        assert_eq!(cpu.reg.get_reg(u3::new(0)), value);
                        assert_eq!(cpu.bus.read_byte(address), Some(value));

                        // One-byte instruction.
                        assert_eq!(cpu.pc, 0xC101);

                        // C is an address source, not a destination.
                        assert_eq!(cpu.reg.get_reg(u3::new(3)), offset);
                        assert_eq!(cpu.reg.get_reg(u3::new(2)), 0x12);

                        assert_eq!(cpu.sp, 0xD000);
                        assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                        assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);

                        assert_transfer_test_flags(&cpu, flags);
                    }
                }
            }
        }
    }

    #[test]
    fn test_a16_accumulator_transfers() {
        use ux::u3;

        let addresses = [0xC234u16, 0xD000, 0xDFFF, 0xE123, 0xFF80, 0xFFFE];

        for opcode in [0xEAu8, 0xFA] {
            for address in addresses {
                for value in [0x00u8, 0x42, 0xA5, 0xFF] {
                    for flags in 0u8..16 {
                        let mut cpu = Cpu::default();

                        cpu.pc = 0xC100;
                        cpu.sp = 0xD000;

                        cpu.reg
                            .set_reg(u3::new(0), if opcode == 0xEA { value } else { 0x5A });
                        cpu.reg.set_pair(u3::new(2), 0x1234);
                        cpu.reg.set_pair(u3::new(4), 0x5678);
                        cpu.reg.set_pair(u3::new(6), 0x9ABC);

                        set_transfer_test_flags(&mut cpu, flags);

                        // Instruction and little-endian address.
                        assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));
                        assert_eq!(cpu.bus.write_byte(0xC101, address as u8), Some(()));
                        assert_eq!(cpu.bus.write_byte(0xC102, (address >> 8) as u8), Some(()));

                        assert_eq!(
                            cpu.bus
                                .write_byte(address, if opcode == 0xEA { 0x33 } else { value }),
                            Some(())
                        );

                        cpu.step().unwrap();

                        assert_eq!(
                            cpu.reg.get_reg(u3::new(0)),
                            value,
                            "opcode={opcode:#04X}, address={address:#06X}"
                        );

                        assert_eq!(cpu.bus.read_byte(address), Some(value));

                        assert_eq!(cpu.pc, 0xC103);
                        assert_eq!(cpu.sp, 0xD000);

                        assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);
                        assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                        assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);

                        assert_transfer_test_flags(&cpu, flags);
                    }
                }
            }
        }
    }

    #[test]
    fn test_memory_transfer_invalid_addresses() {
        use std::io::ErrorKind;
        use ux::u3;

        for opcode in [0xE0u8, 0xF0, 0xE2, 0xF2, 0xEA, 0xFA] {
            let targets = if matches!(opcode, 0xEA | 0xFA) {
                [0x8000u16, 0xFF00, 0xFE00]
            } else {
                [0xFF00u16, 0xFF7F, 0xFF7E]
            };

            for address in targets {
                let mut cpu = Cpu::default();

                cpu.pc = 0xC100;
                cpu.sp = 0xD000;

                cpu.reg.set_reg(u3::new(0), 0xA5);
                cpu.reg.set_pair(u3::new(2), 0x1234);
                cpu.reg.set_pair(u3::new(4), 0x5678);
                cpu.reg.set_pair(u3::new(6), 0x9ABC);

                set_transfer_test_flags(&mut cpu, 0b1011);

                assert_eq!(cpu.bus.write_byte(0xC100, opcode), Some(()));

                let expected_pc = match opcode {
                    0xE0 | 0xF0 => {
                        assert_eq!(cpu.bus.write_byte(0xC101, address as u8), Some(()));
                        0xC102
                    }
                    0xE2 | 0xF2 => {
                        cpu.reg.set_reg(u3::new(3), address as u8);
                        0xC101
                    }
                    0xEA | 0xFA => {
                        assert_eq!(cpu.bus.write_byte(0xC101, address as u8), Some(()));
                        assert_eq!(cpu.bus.write_byte(0xC102, (address >> 8) as u8), Some(()));
                        0xC103
                    }
                    _ => unreachable!(),
                };

                let original_bc = cpu.reg.get_pair(u3::new(2));

                let error = cpu.step().unwrap_err();

                assert_eq!(
                    error.kind(),
                    ErrorKind::Unsupported,
                    "opcode={opcode:#04X}, address={address:#06X}"
                );

                assert_eq!(cpu.pc, expected_pc);
                assert_eq!(cpu.sp, 0xD000);

                // A must not change on failed reads.
                assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
                assert_eq!(cpu.reg.get_pair(u3::new(2)), original_bc);
                assert_eq!(cpu.reg.get_pair(u3::new(4)), 0x5678);
                assert_eq!(cpu.reg.get_pair(u3::new(6)), 0x9ABC);

                assert_transfer_test_flags(&cpu, 0b1011);
            }
        }
    }

    #[test]
    fn test_memory_transfer_operand_fetch_failures() {
        use std::io::ErrorKind;
        use ux::u3;

        let cases = [
            (0xE0u8, 0xFDFFu16),
            (0xF0, 0xFDFF),
            (0xEA, 0xFDFF),
            (0xEA, 0xFDFE),
            (0xFA, 0xFDFF),
            (0xFA, 0xFDFE),
        ];

        for (opcode, start_pc) in cases {
            let mut cpu = Cpu::default();

            cpu.pc = start_pc;
            cpu.sp = 0xD000;

            cpu.reg.set_reg(u3::new(0), 0xA5);
            cpu.reg.set_pair(u3::new(2), 0x1234);

            set_transfer_test_flags(&mut cpu, 0b1011);

            assert_eq!(cpu.bus.write_byte(start_pc, opcode), Some(()));

            if start_pc == 0xFDFE {
                // First address byte succeeds.
                // Second address byte at 0xFE00 fails.
                assert_eq!(cpu.bus.write_byte(0xFDFF, 0x34), Some(()));
            }

            let error = cpu.step().unwrap_err();

            assert_eq!(
                error.kind(),
                ErrorKind::UnexpectedEof,
                "opcode={opcode:#04X}, start_pc={start_pc:#06X}"
            );

            assert_eq!(cpu.pc, 0xFE00);
            assert_eq!(cpu.sp, 0xD000);
            assert_eq!(cpu.reg.get_reg(u3::new(0)), 0xA5);
            assert_eq!(cpu.reg.get_pair(u3::new(2)), 0x1234);

            assert_transfer_test_flags(&cpu, 0b1011);
        }
    }

    #[test]
    fn test_memory_transfer_sequence() {
        use ux::u3;

        let mut cpu = Cpu::default();

        cpu.pc = 0xC100;
        cpu.sp = 0xD000;

        cpu.reg.set_reg(u3::new(0), 0xA5);
        cpu.reg.set_reg(u3::new(3), 0x81); // C
        set_transfer_test_flags(&mut cpu, 0b1011);

        let program: [u8; 18] = [
            0xE0, 0x80, // LDH (0x80),A
            0x3E, 0x00, // LD A,0
            0xF0, 0x80, // LDH A,(0x80)
            0xE2, // LD (C),A
            0x3E, 0x00, // LD A,0
            0xF2, // LD A,(C)
            0xEA, 0x34, 0xC2, // LD (0xC234),A
            0x3E, 0x00, // LD A,0
            0xFA, 0x34, 0xC2, // LD A,(0xC234)
        ];

        for (i, instruction_byte) in program.iter().enumerate() {
            assert_eq!(
                cpu.bus.write_byte(0xC100 + i as u16, *instruction_byte),
                Some(())
            );
        }

        let expected = [
            (0xC102u16, 0xA5u8),
            (0xC104, 0x00),
            (0xC106, 0xA5),
            (0xC107, 0xA5),
            (0xC109, 0x00),
            (0xC10A, 0xA5),
            (0xC10D, 0xA5),
            (0xC10F, 0x00),
            (0xC112, 0xA5),
        ];

        for (step, (expected_pc, expected_a)) in expected.into_iter().enumerate() {
            cpu.step().unwrap();

            assert_eq!(cpu.pc, expected_pc, "Wrong PC after step {step}");
            assert_eq!(
                cpu.reg.get_reg(u3::new(0)),
                expected_a,
                "Wrong A after step {step}"
            );

            assert_eq!(cpu.sp, 0xD000);
            assert_transfer_test_flags(&cpu, 0b1011);
        }

        assert_eq!(cpu.bus.read_byte(0xFF80), Some(0xA5));
        assert_eq!(cpu.bus.read_byte(0xFF81), Some(0xA5));
        assert_eq!(cpu.bus.read_byte(0xC234), Some(0xA5));
        assert_eq!(cpu.reg.get_reg(u3::new(3)), 0x81);
    }

    #[test]
    fn test_di() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0xF3);

        // Interrupts enabled, with an EI pending.
        cpu.ime = (true, true, IntAct::None);

        assert!(cpu.step().is_ok());

        assert_eq!(cpu.pc, 0xC001);
        assert!(!cpu.ime.0);
        assert!(!cpu.ime.1);
        assert!(matches!(cpu.ime.2, IntAct::Di));
    }

    #[test]
    fn test_ei() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0xFB);

        cpu.ime = (false, false, IntAct::None);

        assert!(cpu.step().is_ok());

        assert_eq!(cpu.pc, 0xC001);
        assert!(!cpu.ime.0); // Not enabled immediately
        assert!(cpu.ime.1); // Enable is pending
        assert!(matches!(cpu.ime.2, IntAct::Ei));
    }

    #[test]
    fn test_ei_then_nop() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;

        cpu.bus.write_byte(0xC000, 0xFB); // EI
        cpu.bus.write_byte(0xC001, 0x00); // NOP

        assert!(cpu.step().is_ok());
        assert!(!cpu.ime.0);
        assert!(cpu.ime.1);

        assert!(cpu.step().is_ok());
        assert!(cpu.ime.0);
        assert!(!cpu.ime.1);
        assert!(matches!(cpu.ime.2, IntAct::None));
        assert_eq!(cpu.pc, 0xC002);
    }

    #[test]
    fn test_ei_then_di() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;

        cpu.bus.write_byte(0xC000, 0xFB); // EI
        cpu.bus.write_byte(0xC001, 0xF3); // DI
        cpu.bus.write_byte(0xC002, 0x00); // NOP

        assert!(cpu.step().is_ok());
        assert!(!cpu.ime.0);
        assert!(cpu.ime.1);

        assert!(cpu.step().is_ok());
        assert!(!cpu.ime.0);
        assert!(!cpu.ime.1);
        assert!(matches!(cpu.ime.2, IntAct::Di));

        assert!(cpu.step().is_ok());
        assert!(!cpu.ime.0);
        assert!(!cpu.ime.1);
        assert_eq!(cpu.pc, 0xC003);
    }

    #[test]
    fn test_ei_then_ei() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;

        cpu.bus.write_byte(0xC000, 0xFB); // EI
        cpu.bus.write_byte(0xC001, 0xFB); // EI
        cpu.bus.write_byte(0xC002, 0x00); // NOP

        // First EI schedules an enable.
        assert!(cpu.step().is_ok());
        assert!(!cpu.ime.0);
        assert!(cpu.ime.1);

        // First EI takes effect; second EI schedules another.
        assert!(cpu.step().is_ok());
        assert!(cpu.ime.0);
        assert!(cpu.ime.1);
        assert!(matches!(cpu.ime.2, IntAct::Ei));

        // NOP consumes the second scheduled enable.
        assert!(cpu.step().is_ok());
        assert!(cpu.ime.0);
        assert!(!cpu.ime.1);
        assert_eq!(cpu.pc, 0xC003);
    }

    #[test]
    fn test_ei_does_not_activate_after_failed_instruction() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;

        cpu.bus.write_byte(0xC000, 0xFB); // EI
        cpu.bus.write_byte(0xC001, 0xD3); // Invalid opcode

        assert!(cpu.step().is_ok());
        assert!(!cpu.ime.0);
        assert!(cpu.ime.1);

        assert!(cpu.step().is_err());

        // No successfully completed following instruction.
        assert!(!cpu.ime.0);
        assert!(cpu.ime.1);
    }

    #[test]
    fn test_halt() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;
        cpu.bus.write_byte(0xC000, 0x76);

        assert!(cpu.step().is_ok());
        assert_eq!(cpu.pc, 0xC001);
        assert!(cpu.halted);
    }

    #[test]
    fn test_stop() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xC000;

        cpu.bus.write_byte(0xC000, 0x10);
        cpu.bus.write_byte(0xC001, 0x00);

        assert!(cpu.step().is_ok());
        assert_eq!(cpu.pc, 0xC002);
        assert!(cpu.stopped);
    }

    #[test]
    fn test_stop_padding_fetch_error() {
        let mut cpu = Cpu::default();
        cpu.pc = 0xFDFF;

        cpu.bus.write_byte(0xFDFF, 0x10);

        assert_eq!(cpu.step().unwrap_err().kind(), ErrorKind::UnexpectedEof);

        assert_eq!(cpu.pc, 0xFE00);
        assert!(!cpu.stopped);
    }
}
