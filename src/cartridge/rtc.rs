use std::io::{Error, ErrorKind};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Default, Clone, Copy)]
struct RTCReg {
    seconds: u8,
    minutes: u8,
    hours: u8,
    days: u16,
    halt: bool,
    carry: bool,
}

#[derive(Debug)]
pub(super) struct RTCStr {
    current: RTCReg,
    latched: RTCReg,
    latch_val: u8,
    last_update: u64,
}

impl Default for RTCStr {
    fn default() -> Self {
        RTCStr {
            current: RTCReg::default(),
            latched: RTCReg::default(),
            latch_val: 0xFF,
            last_update: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        }
    }
}

impl RTCStr {
    fn update(&mut self) {
        let now: u64 = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        if self.current.halt || now.saturating_sub(self.last_update) == 0 {
            return;
        }

        let mut total = self.current.days as u64 * 86400
            + self.current.hours as u64 * 3600
            + self.current.minutes as u64 * 60
            + self.current.seconds as u64
            + now.saturating_sub(self.last_update);

        let days = total / 86400;

        if days >= 512 {
            self.current.carry = true;
        }

        self.current.days = (days % 512) as u16;
        total %= 86400;

        self.current.hours = (total / 3600) as u8;
        total %= 3600;

        self.current.minutes = (total / 60) as u8;
        self.current.seconds = (total % 60) as u8;

        self.last_update = now;
    }

    pub(super) fn read(&self, reg: u8) -> u8 {
        match reg {
            0x08 => self.latched.seconds,
            0x09 => self.latched.minutes,
            0x0A => self.latched.hours,
            0x0B => (self.latched.days & 0x00FF) as u8,
            0x0C => {
                let mut res: u8 = 0x0;
                res |= (self.latched.carry as u8) << 7;
                res |= (self.latched.halt as u8) << 6;
                res |= ((self.latched.days & 0x0100) >> 8) as u8;
                res
            }
            _ => 0xFF,
        }
    }

    pub(super) fn write(&mut self, reg: u8, byte: u8) {
        self.update();
        match reg {
            0x08 => self.current.seconds = byte & 0x3F,
            0x09 => self.current.minutes = byte & 0x3F,
            0x0A => self.current.hours = byte & 0x1F,
            0x0B => self.current.days = self.current.days & 0x0100 | byte as u16,
            0x0C => {
                self.current.carry = byte & 0x80 != 0;
                self.current.halt = byte & 0x40 != 0;
                self.current.days = self.current.days & 0x00FF | ((byte & 0x01) as u16) << 8;
            }
            _ => (),
        }
    }

    pub(super) fn latch(&mut self, byte: u8) {
        if self.latch_val == 0x00 && byte == 0x01 {
            self.update();
            self.latched = self.current;
        }

        self.latch_val = byte;
    }

    pub(super) fn save(&mut self, path: &str) -> Result<(), Error> {
        self.update();

        let mut data = [0u8; 13];

        data[0] = self.current.seconds;
        data[1] = self.current.minutes;
        data[2] = self.current.hours;
        data[3] = (self.current.days & 0x00FF) as u8;

        data[4] = ((self.current.days >> 8) & 0x01) as u8
            | ((self.current.halt as u8) << 6)
            | ((self.current.carry as u8) << 7);

        data[5..13].copy_from_slice(&self.last_update.to_le_bytes());

        std::fs::write(path, data)
    }

    pub(super) fn load(&mut self, path: &str) -> Result<(), Error> {
        let data = std::fs::read(path)?;

        if data.len() != 13 {
            return Err(Error::new(ErrorKind::InvalidData, "invalid RTC file size"));
        }

        if data[0] > 0x3F || data[1] > 0x3F || data[2] > 0x1F || data[4] & 0x3E != 0 {
            return Err(Error::new(ErrorKind::InvalidData, "invalid RTC registers"));
        }

        let current = RTCReg {
            seconds: data[0],
            minutes: data[1],
            hours: data[2],
            days: data[3] as u16 | (((data[4] & 0x01) as u16) << 8),
            halt: data[4] & 0x40 != 0,
            carry: data[4] & 0x80 != 0,
        };

        let last_update = u64::from_le_bytes(data[5..13].try_into().unwrap());

        self.current = current;
        self.last_update = last_update;

        self.update();

        self.latched = self.current;
        self.latch_val = 0xFF;

        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cartridge/rtc.rs"]
mod rtc;
