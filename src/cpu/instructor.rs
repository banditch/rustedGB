use crate::cpu::{IntAct, interrupt::Interrupt};

use super::{Cpu, cb::cb_prefix};
use std::io::{Error, ErrorKind};

use ux::*;

pub(super) fn read_operand(cpu: &mut Cpu, opr: u3) -> Result<u8, Error> {
    if opr == u3::new(0b111) {
        Ok(cpu.reg.get_reg(u3::new(0)))
    } else if opr == u3::new(0b110) {
        Ok(cpu
            .read_mem(cpu.reg.get_pair(opr))
            .ok_or(Error::new(ErrorKind::InvalidData, "could not read operand"))?)
    } else {
        Ok(cpu.reg.get_reg(opr + u3::new(2)))
    }
}

pub(super) fn write_operand(cpu: &mut Cpu, opr: u3, val: u8) -> Result<(), Error> {
    if opr == u3::new(0b111) {
        cpu.reg.set_reg(u3::new(0), val)
    } else if opr == u3::new(0b110) {
        cpu.write_mem(cpu.reg.get_pair(opr), val).ok_or(Error::new(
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
                self.add_pc(1);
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
            0x76 => {
                if !self.ime.0 && !self.pending()?.is_empty() {
                    self.halted.1 = true;
                } else {
                    self.halted.0 = true
                }
                Ok(())
            }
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
            0xF9 => Ok({
                self.sp = self.reg.get_pair(u3::new(6));
                self.t.0 += 4
            }),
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
        };
        cpu.t.0 += 4;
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
    cpu.t.0 += 4;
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
        cpu.write_mem(addr, cpu.reg.get_reg(u3::new(0)))
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?
    } else {
        let val = if *byte == 0x2A || *byte == 0x3A {
            cpu.read_mem_idu(addr)
        } else {
            cpu.read_mem(addr)
        }
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
        cpu.reg.set_reg(u3::new(0), val)
    }

    Ok(())
}

fn inc_dec_16(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let (op, pair): (bool, u8) = (((byte & 0b00001000) >> 3) == 0, (byte & 0b00110000) >> 4);
    cpu.t.0 += 4;
    cpu.tick_components(cpu.t.0 - cpu.t.1);
    cpu.t.1 = cpu.t.0;
    let addr = if pair == 0b11 {
        cpu.sp
    } else {
        cpu.reg.get_pair(u3::new(2 + 2 * pair))
    };

    cpu.bus.ppu.oam_write_corruption(addr);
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
        cpu.t.0 += 4;
        cpu.tick_components(cpu.t.0 - cpu.t.1);
        cpu.t.1 = cpu.t.0;
        cpu.bus.ppu.oam_write_corruption(cpu.sp);

        cpu.sp = cpu.sp.wrapping_sub(1);
        cpu.write_mem(cpu.sp, cpu.reg.get_reg(reg))
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;
        cpu.sp = cpu.sp.wrapping_sub(1);
        cpu.write_mem(cpu.sp, cpu.reg.get_reg(reg + u3::new(1)))
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;
        Ok(())
    }
    fn pop(cpu: &mut Cpu, reg: u3) -> Result<(), Error> {
        let mut byte: u16 = 0x0;
        byte |= cpu.read_mem_idu(cpu.sp).ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))? as u16;
        cpu.sp = cpu.sp.wrapping_add(1);
        byte |= (cpu.read_mem(cpu.sp).ok_or(Error::new(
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
    byte |= cpu.read_mem(cpu.sp).ok_or(Error::new(
        ErrorKind::Unsupported,
        "memory region not suported yet",
    ))? as u16;
    cpu.sp = cpu.sp.wrapping_add(1);
    byte |= (cpu.read_mem(cpu.sp).ok_or(Error::new(
        ErrorKind::Unsupported,
        "memory region not suported yet",
    ))? as u16)
        << 8;
    cpu.sp = cpu.sp.wrapping_add(1);
    cpu.pc = byte;
    cpu.t.0 += 4;
    Ok(())
}

fn uncond_call(cpu: &mut Cpu) -> Result<(), Error> {
    cpu.t.0 += 4;

    let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);

    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.write_mem(cpu.sp, (cpu.pc >> 8) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.write_mem(cpu.sp, (cpu.pc & 0xFF) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;

    cpu.pc = (high as u16) << 8 | low as u16;

    Ok(())
}

fn cond_ret(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    cpu.t.0 += 4;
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
    cpu.write_mem(cpu.sp, (cpu.pc >> 8) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.write_mem(cpu.sp, (cpu.pc & 0xFF) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;

    cpu.pc = (high as u16) << 8 | low as u16;
    cpu.t.0 += 4;
    Ok(())
}

fn abs_jump(cpu: &mut Cpu) -> Result<(), Error> {
    let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);
    cpu.pc = (high as u16) << 8 | low as u16;
    cpu.t.0 += 4;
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
    cpu.t.0 += 4;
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
    cpu.t.0 += 4;
    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.write_mem(cpu.sp, (cpu.pc >> 8) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.sp = cpu.sp.wrapping_sub(1);
    cpu.write_mem(cpu.sp, (cpu.pc & 0xFF) as u8)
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
    cpu.write_mem(addr, (cpu.sp & 0xFF) as u8)
        .ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
    cpu.write_mem(addr.wrapping_add(1), ((cpu.sp & 0xFF00) >> 8) as u8)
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
    cpu.t.0 += 8;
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
    cpu.t.0 += 4;
    Ok(())
}

fn mem_trans(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    match byte {
        0xE0 => {
            let off = cpu.fetch()?;
            cpu.write_mem(0xFF00 + off as u16, cpu.reg.get_reg(u3::new(0)))
                .ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?;
        }
        0xF0 => {
            let off = cpu.fetch()?;
            let val = cpu.read_mem(0xFF00 + off as u16).ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;
            cpu.reg.set_reg(u3::new(0), val);
        }
        0xE2 => {
            let off = cpu.reg.get_reg(u3::new(3));
            cpu.write_mem(0xFF00 + off as u16, cpu.reg.get_reg(u3::new(0)))
                .ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?;
        }
        0xEA => {
            let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);
            cpu.write_mem((high as u16) << 8 | low as u16, cpu.reg.get_reg(u3::new(0)))
                .ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?;
        }
        0xF2 => {
            let off = cpu.reg.get_reg(u3::new(3));
            let val = cpu.read_mem(0xFF00 + off as u16).ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;
            cpu.reg.set_reg(u3::new(0), val);
        }
        0xFA => {
            let (low, high): (u8, u8) = (cpu.fetch()?, cpu.fetch()?);
            let val = cpu
                .read_mem((high as u16) << 8 | low as u16)
                .ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))?;
            cpu.reg.set_reg(u3::new(0), val);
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
#[path = "../../tests/unit/cpu/instructor.rs"]
mod instructor;
