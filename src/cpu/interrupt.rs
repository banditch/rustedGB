use crate::cpu::Cpu;

use std::io::{Error, ErrorKind};

#[derive(Clone, Copy)]
pub enum IntType {
    VBlank,
    LCDStat,
    Timer,
    Serial,
    Joypad,
}

pub trait Interrupt {
    fn pending(&self) -> Result<Vec<IntType>, Error>;
    fn highest(&self, pen: Vec<IntType>) -> Option<IntType>;
    fn service(&mut self, int: IntType) -> Result<(), Error>;
    fn handle(&mut self) -> Result<bool, Error>;
}

impl Interrupt for Cpu {
    fn pending(&self) -> Result<Vec<IntType>, Error> {
        let mut res: Vec<IntType> = Vec::new();
        let iereg: u8 = self.bus.read_byte(0xFFFF).ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
        let ifreg = self.bus.read_byte(0xFF0F).ok_or(Error::new(
            ErrorKind::Unsupported,
            "memory region not suported yet",
        ))?;
        for t in [
            IntType::VBlank,
            IntType::LCDStat,
            IntType::Timer,
            IntType::Serial,
            IntType::Joypad,
        ] {
            if (iereg >> t as u8) & 0x01 == 1 && (ifreg >> t as u8) & 0x01 == 1 {
                res.push(t);
            }
        }
        Ok(res)
    }

    fn highest(&self, pen: Vec<IntType>) -> Option<IntType> {
        if pen.len() == 0 {
            None
        } else {
            pen.first().copied()
        }
    }

    fn service(&mut self, int: IntType) -> Result<(), Error> {
        (self.ime.0, self.ime.1) = (false, false);
        self.bus
            .write_byte(
                0xFF0F,
                self.bus.read_byte(0xFF0F).ok_or(Error::new(
                    ErrorKind::Unsupported,
                    "memory region not suported yet",
                ))? & !(0x1 << int as u8),
            )
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;

        self.sp = self.sp.wrapping_sub(1);
        self.bus
            .write_byte(self.sp, (self.pc >> 8) as u8)
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;
        self.sp = self.sp.wrapping_sub(1);
        self.bus
            .write_byte(self.sp, (self.pc & 0xFF) as u8)
            .ok_or(Error::new(
                ErrorKind::Unsupported,
                "memory region not suported yet",
            ))?;

        self.pc = 0x0040 + (int as u16) * 8;
        self.halted.0 = false;
        Ok(())
    }

    fn handle(&mut self) -> Result<bool, Error> {
        let pen = self.pending()?;
        if !pen.is_empty() {
            if self.ime.0 == false {
                self.halted.0 = false;
            } else {
                self.service(self.highest(pen).ok_or(Error::new(
                    ErrorKind::InvalidData,
                    "error fetching highest interrupt",
                ))?)?;
                return Ok(true);
            }
        }

        Ok(false)
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cpu/interrupt.rs"]
mod interrupt;
