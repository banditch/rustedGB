use std::io::{Error, ErrorKind};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const RTC_CYCLES_PER_SECOND: u64 = 4_194_304;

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
    last_update: Duration,
    subseconds: Duration,
    cycle_counter: u64,
    cycle_clock: bool,
}

impl Default for RTCStr {
    fn default() -> Self {
        RTCStr {
            current: RTCReg::default(),
            latched: RTCReg::default(),
            latch_val: 0xFF,
            last_update: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default(),
            subseconds: Duration::ZERO,
            cycle_counter: 0x0,
            cycle_clock: false,
        }
    }
}

impl RTCStr {
    pub(super) fn tick_cycles(&mut self, cycles: u64) {
        if !self.cycle_clock || self.current.halt {
            return;
        }

        self.cycle_counter += cycles;

        while self.cycle_counter >= RTC_CYCLES_PER_SECOND {
            self.cycle_counter -= RTC_CYCLES_PER_SECOND;
            self.tick();
        }
    }

    fn tick(&mut self) {
        if self.current.seconds == 59 {
            self.current.seconds = 0;
            if self.current.minutes == 59 {
                self.current.minutes = 0;
                if self.current.hours == 23 {
                    self.current.hours = 0;
                    if self.current.days == 511 {
                        self.current.days = 0;
                        self.current.carry = true;
                    } else {
                        self.current.days += 1
                    }
                } else if self.current.hours == 31 {
                    self.current.hours = 0;
                } else {
                    self.current.hours += 1
                }
            } else if self.current.minutes == 63 {
                self.current.minutes = 0;
            } else {
                self.current.minutes += 1
            }
        } else if self.current.seconds == 63 {
            self.current.seconds = 0;
        } else {
            self.current.seconds += 1;
        }
    }

    fn update(&mut self) {
        if self.cycle_clock {
            return;
        }

        let now: Duration = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();

        if self.current.halt {
            self.last_update = now;
            return;
        }

        if now.saturating_sub(self.last_update) == Duration::new(0, 0) {
            return;
        }

        let elapsed = now.saturating_sub(self.last_update);

        self.subseconds += elapsed;

        let seconds = self.subseconds.as_secs();

        self.subseconds -= Duration::from_secs(seconds);

        for _ in 0..seconds {
            self.tick();
        }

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
            0x08 => {
                self.current.seconds = byte & 0x3F;
                self.subseconds = Duration::ZERO;
                self.cycle_counter = 0;
            }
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

        if self.cycle_clock {
            self.subseconds =
                Duration::from_nanos(self.cycle_counter * 1_000_000_000 / RTC_CYCLES_PER_SECOND);

            self.last_update = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default();
        }

        let mut data = [0u8; 21];

        data[0] = self.current.seconds;
        data[1] = self.current.minutes;
        data[2] = self.current.hours;
        data[3] = (self.current.days & 0x00FF) as u8;

        data[4] = ((self.current.days >> 8) & 0x01) as u8
            | ((self.current.halt as u8) << 6)
            | ((self.current.carry as u8) << 7);

        data[5..13].copy_from_slice(&self.last_update.as_secs().to_le_bytes());

        data[13..17].copy_from_slice(&self.last_update.subsec_nanos().to_le_bytes());

        data[17..21].copy_from_slice(&self.subseconds.subsec_nanos().to_le_bytes());

        std::fs::write(path, data)
    }

    pub(super) fn load(&mut self, path: &str) -> Result<(), Error> {
        let data = std::fs::read(path)?;

        if data.len() != 21 {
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

        let secs = u64::from_le_bytes(data[5..13].try_into().unwrap());
        let nanos = u32::from_le_bytes(data[13..17].try_into().unwrap());
        let subseconds = u32::from_le_bytes(data[17..21].try_into().unwrap());

        if nanos >= 1_000_000_000 || subseconds >= 1_000_000_000 {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "invalid RTC nanoseconds",
            ));
        }

        let was_cycle_clock = self.cycle_clock;
        self.cycle_clock = false;
        self.cycle_counter = 0;

        self.current = current;
        self.last_update = Duration::new(secs, nanos);
        self.subseconds = Duration::new(0, subseconds);

        self.update();

        if was_cycle_clock {
            self.use_cycle_clock();
        }

        self.latched = self.current;
        self.latch_val = 0xFF;

        Ok(())
    }

    pub(super) fn use_cycle_clock(&mut self) {
        if !self.cycle_clock {
            self.update();

            self.cycle_counter =
                u64::from(self.subseconds.subsec_nanos()) * RTC_CYCLES_PER_SECOND / 1_000_000_000;

            self.cycle_clock = true;
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/cartridge/rtc.rs"]
mod rtc;
