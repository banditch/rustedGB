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
        self.halted = false;
        Ok(())
    }

    fn handle(&mut self) -> Result<bool, Error> {
        let pen = self.pending()?;
        if !pen.is_empty() {
            if self.ime.0 == false {
                self.halted = false;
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
mod tests {
    use super::*;

    // Comparamos los índices de las interrupciones
    // para no necesitar PartialEq en IntType.
    fn pending_ids(cpu: &Cpu) -> Vec<u8> {
        cpu.pending()
            .expect("pending() should succeed")
            .into_iter()
            .map(|interrupt| interrupt as u8)
            .collect()
    }

    #[test]
    fn test_pending_no_interrupts() {
        let cpu = Cpu::default();

        assert!(pending_ids(&cpu).is_empty());
    }

    #[test]
    fn test_pending_each_interrupt() {
        for bit in 0..5u8 {
            let mut cpu = Cpu::default();
            let mask = 1u8 << bit;

            assert_eq!(cpu.bus.write_byte(0xFFFF, mask), Some(()));
            assert_eq!(cpu.bus.write_byte(0xFF0F, mask), Some(()));

            assert_eq!(
                pending_ids(&cpu),
                vec![bit],
                "Interrupt bit {bit} was not detected"
            );
        }
    }

    #[test]
    fn test_pending_requires_both_ie_and_if() {
        let mut cpu = Cpu::default();

        // VBlank enabled, Timer requested.
        cpu.bus.write_byte(0xFFFF, 0b0000_0001);
        cpu.bus.write_byte(0xFF0F, 0b0000_0100);

        assert!(pending_ids(&cpu).is_empty());

        // Enable Timer too.
        cpu.bus.write_byte(0xFFFF, 0b0000_0101);

        assert_eq!(pending_ids(&cpu), vec![2]);
    }

    #[test]
    fn test_pending_multiple_interrupts_priority_order() {
        let mut cpu = Cpu::default();

        // All five interrupts enabled.
        cpu.bus.write_byte(0xFFFF, 0b0001_1111);

        // VBlank, LCD STAT, Joypad requested.
        cpu.bus.write_byte(0xFF0F, 0b0001_0011);

        assert_eq!(pending_ids(&cpu), vec![0, 1, 4]);
    }

    #[test]
    fn test_pending_ignores_unused_bits() {
        let mut cpu = Cpu::default();

        // Only bits 5, 6 and 7 are set.
        cpu.bus.write_byte(0xFFFF, 0b1110_0000);
        cpu.bus.write_byte(0xFF0F, 0b1110_0000);

        assert!(pending_ids(&cpu).is_empty());
    }

    #[test]
    fn test_pending_independent_of_ime() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xFFFF, 0b0000_0101);
        cpu.bus.write_byte(0xFF0F, 0b0000_0101);

        cpu.ime.0 = false;
        assert_eq!(pending_ids(&cpu), vec![0, 2]);

        cpu.ime.0 = true;
        assert_eq!(pending_ids(&cpu), vec![0, 2]);
    }

    #[test]
    fn test_pending_does_not_clear_requests() {
        let mut cpu = Cpu::default();

        cpu.bus.write_byte(0xFFFF, 0b0000_0001);
        cpu.bus.write_byte(0xFF0F, 0b0001_0001);

        assert_eq!(pending_ids(&cpu), vec![0]);

        // Checking pending interrupts must not modify IE/IF.
        assert_eq!(cpu.bus.read_byte(0xFFFF), Some(0b0000_0001));
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_0001));
    }

    #[test]
    fn test_service_all_interrupts() {
        let cases = [
            (IntType::VBlank, 0u8, 0x0040u16),
            (IntType::LCDStat, 1, 0x0048),
            (IntType::Timer, 2, 0x0050),
            (IntType::Serial, 3, 0x0058),
            (IntType::Joypad, 4, 0x0060),
        ];

        for (interrupt, bit, vector) in cases {
            let mut cpu = Cpu::default();

            cpu.pc = 0xC123;
            cpu.sp = 0xD000;
            cpu.halted = true;
            cpu.ime.0 = true;
            cpu.ime.1 = true;

            // Enable and request all five interrupts.
            assert_eq!(cpu.bus.write_byte(0xFFFF, 0b0001_1111), Some(()));
            assert_eq!(cpu.bus.write_byte(0xFF0F, 0b0001_1111), Some(()));

            assert!(cpu.service(interrupt).is_ok());

            // Jump to the correct interrupt vector.
            assert_eq!(cpu.pc, vector);

            // Stack pointer decreases by two.
            assert_eq!(cpu.sp, 0xCFFE);

            // Original PC is stored little-endian.
            assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x23));
            assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC1));

            // IME and delayed enable are disabled.
            assert!(!cpu.ime.0);
            assert!(!cpu.ime.1);

            // CPU leaves HALT.
            assert!(!cpu.halted);

            // Only the serviced interrupt is cleared.
            assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_1111 & !(1u8 << bit)));

            // IE must remain unchanged.
            assert_eq!(cpu.bus.read_byte(0xFFFF), Some(0b0001_1111));
        }
    }

    #[test]
    fn test_service_first_stack_write_error() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC123;
        cpu.sp = 0xFE01;
        cpu.halted = true;
        cpu.ime.0 = true;
        cpu.ime.1 = true;

        cpu.bus.write_byte(0xFF0F, 0b0001_1111);

        assert_eq!(
            cpu.service(IntType::VBlank).unwrap_err().kind(),
            std::io::ErrorKind::Unsupported
        );

        // SP was decremented before the failed write.
        assert_eq!(cpu.sp, 0xFE00);

        // PC was not redirected.
        assert_eq!(cpu.pc, 0xC123);

        // IME was disabled at the beginning.
        assert!(!cpu.ime.0);
        assert!(!cpu.ime.1);

        // IF was already updated before the failure.
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_1110));

        // Service did not reach the HALT reset.
        assert!(cpu.halted);
    }

    #[test]
    fn test_service_second_stack_write_error() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC123;
        cpu.sp = 0xFF81;
        cpu.ime.0 = true;
        cpu.ime.1 = true;

        cpu.bus.write_byte(0xFF0F, 0b0001_1111);

        assert_eq!(
            cpu.service(IntType::Timer).unwrap_err().kind(),
            std::io::ErrorKind::Unsupported
        );

        // Both decrements happened.
        assert_eq!(cpu.sp, 0xFF7F);

        // High byte of PC was written successfully.
        assert_eq!(cpu.bus.read_byte(0xFF80), Some(0xC1));

        // PC was not redirected after the error.
        assert_eq!(cpu.pc, 0xC123);

        assert!(!cpu.ime.0);
        assert!(!cpu.ime.1);

        // Timer request was cleared before the error.
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_1011));
    }

    #[test]
    fn test_highest_priority() {
        let cpu = Cpu::default();

        assert_eq!(cpu.highest(vec![]).map(|i| i as u8), None);

        assert_eq!(cpu.highest(vec![IntType::Timer]).map(|i| i as u8), Some(2));

        assert_eq!(
            cpu.highest(vec![IntType::VBlank, IntType::Timer, IntType::Joypad,])
                .map(|i| i as u8),
            Some(0)
        );
    }

    #[test]
    fn test_handle_no_pending_interrupts() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC123;
        cpu.sp = 0xD000;
        cpu.halted = true;
        cpu.ime.0 = true;

        // Different interrupt bits: no enabled request.
        cpu.bus.write_byte(0xFFFF, 0b0000_0001);
        cpu.bus.write_byte(0xFF0F, 0b0000_0100);

        assert!(cpu.handle().is_ok());

        assert_eq!(cpu.pc, 0xC123);
        assert_eq!(cpu.sp, 0xD000);
        assert!(cpu.halted);
        assert!(cpu.ime.0);

        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0000_0100));
    }

    #[test]
    fn test_handle_ime_disabled_wakes_halt() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC123;
        cpu.sp = 0xD000;
        cpu.halted = true;
        cpu.ime.0 = false;

        cpu.bus.write_byte(0xFFFF, 0b0000_0101);
        cpu.bus.write_byte(0xFF0F, 0b0000_0101);

        assert!(cpu.handle().is_ok());

        // Wakes from HALT without servicing interrupts.
        assert!(!cpu.halted);
        assert!(!cpu.ime.0);

        assert_eq!(cpu.pc, 0xC123);
        assert_eq!(cpu.sp, 0xD000);

        // Requests remain pending.
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0000_0101));
    }

    #[test]
    fn test_handle_services_highest_priority() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC123;
        cpu.sp = 0xD000;
        cpu.halted = true;
        cpu.ime.0 = true;
        cpu.ime.1 = true;

        // Enable every interrupt.
        cpu.bus.write_byte(0xFFFF, 0b0001_1111);

        // Request VBlank, Timer and Joypad.
        cpu.bus.write_byte(0xFF0F, 0b0001_0101);

        assert!(cpu.handle().is_ok());

        // VBlank has the highest priority.
        assert_eq!(cpu.pc, 0x0040);

        // Old PC was pushed onto the stack.
        assert_eq!(cpu.sp, 0xCFFE);
        assert_eq!(cpu.bus.read_byte(0xCFFE), Some(0x23));
        assert_eq!(cpu.bus.read_byte(0xCFFF), Some(0xC1));

        // Interrupt servicing disables IME.
        assert!(!cpu.ime.0);
        assert!(!cpu.ime.1);
        assert!(!cpu.halted);

        // Only VBlank request was cleared.
        assert_eq!(cpu.bus.read_byte(0xFF0F), Some(0b0001_0100));

        // All interrupts remain enabled in IE.
        assert_eq!(cpu.bus.read_byte(0xFFFF), Some(0b0001_1111));
    }

    #[test]
    fn test_handle_propagates_service_error() {
        let mut cpu = Cpu::default();

        cpu.pc = 0xC123;
        cpu.sp = 0xFE01;
        cpu.ime.0 = true;

        cpu.bus.write_byte(0xFFFF, 0b0000_0001);
        cpu.bus.write_byte(0xFF0F, 0b0000_0001);

        // First stack write attempts address 0xFE00.
        assert_eq!(cpu.handle().unwrap_err().kind(), ErrorKind::Unsupported);

        assert_eq!(cpu.pc, 0xC123);
        assert_eq!(cpu.sp, 0xFE00);
        assert!(!cpu.ime.0);
    }
}
