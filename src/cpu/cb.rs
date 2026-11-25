use ux::u3;

use crate::cpu::instructor::{read_operand, write_operand};

use super::Cpu;
use std::io::{Error, ErrorKind};

pub(super) fn cb_prefix(cpu: &mut Cpu) -> Result<(), Error> {
    let byte = cpu.fetch()?;
    match byte {
        0x00..=0x07 => rlc(cpu, &byte),
        0x08..=0x0F => rrc(cpu, &byte),
        0x10..=0x17 => rl(cpu, &byte),
        0x18..=0x1F => rr(cpu, &byte),
        0x20..=0x27 => sla(cpu, &byte),
        0x28..=0x2F => sra(cpu, &byte),
        0x30..=0x37 => swap(cpu, &byte),
        0x38..=0x3F => srl(cpu, &byte),
        0x40..=0x7F => bit(cpu, &byte),
        0x80..=0xBF => res(cpu, &byte),
        0xC0..=0xFF => set(cpu, &byte),
    }
}

fn rlc(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let opr = read_operand(cpu, u3::new(byte & 0x07))?;
    let bit = (opr >> 7) & 0x01;
    write_operand(cpu, u3::new(byte & 0x07), opr << 1 | bit)?;
    cpu.reg.flags.c = bit != 0;
    cpu.reg.flags.z = (opr << 1 | bit) == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn rrc(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let opr = read_operand(cpu, u3::new(byte & 0x07))?;
    let bit = opr & 0x01;
    write_operand(cpu, u3::new(byte & 0x07), opr >> 1 | bit << 7)?;
    cpu.reg.flags.c = bit != 0;
    cpu.reg.flags.z = (opr >> 1 | bit << 7) == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn rl(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let opr = read_operand(cpu, u3::new(byte & 0x07))?;
    let bit = cpu.reg.flags.c as u8;
    cpu.reg.flags.c = (opr >> 7) & 0x01 != 0;
    write_operand(cpu, u3::new(byte & 0x07), opr << 1 | bit)?;
    cpu.reg.flags.z = opr << 1 | bit == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn rr(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let opr = read_operand(cpu, u3::new(byte & 0x07))?;
    let bit = cpu.reg.flags.c as u8;
    cpu.reg.flags.c = opr & 0x01 != 0;
    write_operand(cpu, u3::new(byte & 0x07), opr >> 1 | bit << 7)?;
    cpu.reg.flags.z = opr >> 1 | bit << 7 == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn sla(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let opr = read_operand(cpu, u3::new(byte & 0x07))?;
    cpu.reg.flags.c = (opr >> 7) & 0x01 != 0;
    write_operand(cpu, u3::new(byte & 0x07), opr << 1)?;
    cpu.reg.flags.z = opr << 1 == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn sra(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let opr = read_operand(cpu, u3::new(byte & 0x07))?;
    cpu.reg.flags.c = opr & 0x01 != 0;
    write_operand(cpu, u3::new(byte & 0x07), opr >> 1 | opr & 0x80)?;
    cpu.reg.flags.z = opr >> 1 | opr & 0x80 == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn swap(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let opr = read_operand(cpu, u3::new(byte & 0x07))?;
    let val: u8 = (opr & 0x0F) << 4 | (opr & 0xF0) >> 4;
    write_operand(cpu, u3::new(byte & 0x07), val)?;
    cpu.reg.flags.z = val == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.flags.c = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn srl(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let opr = read_operand(cpu, u3::new(byte & 0x07))?;
    cpu.reg.flags.c = opr & 0x01 != 0;
    write_operand(cpu, u3::new(byte & 0x07), opr >> 1)?;
    cpu.reg.flags.z = opr >> 1 == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = false;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn bit(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let bit = (read_operand(cpu, u3::new(byte & 0x07))? >> ((byte & 0x38) >> 3)) & 0x01;
    cpu.reg.flags.z = bit == 0;
    cpu.reg.flags.n = false;
    cpu.reg.flags.h = true;
    cpu.reg.update_flag_reg();
    Ok(())
}

fn res(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let val = read_operand(cpu, u3::new(byte & 0x07))? & !(0x01 << ((byte & 0x38) >> 3));
    write_operand(cpu, u3::new(byte & 0x07), val)
}

fn set(cpu: &mut Cpu, byte: &u8) -> Result<(), Error> {
    let val = read_operand(cpu, u3::new(byte & 0x07))? | (0x01 << ((byte & 0x38) >> 3));
    write_operand(cpu, u3::new(byte & 0x07), val)
}

#[cfg(test)]
#[path = "../../tests/unit/cpu/cb.rs"]
mod cb;
