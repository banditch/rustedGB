use crate::bus::PostBootDmg;

#[derive(Debug, Default)]
pub struct Timer {
    pub div: u16,
    pub tima: (u8, Option<u8>, bool),
    pub tma: u8,
    pub tac: u8,
}

impl PostBootDmg for Timer {
    fn post() -> Timer {
        Timer {
            div: 0xABC8,
            tima: (0x00, None, false),
            tma: 0x00,
            tac: 0x00,
        }
    }
}

impl Timer {
    pub fn inc_tima(&mut self) {
        if self.tima.1.is_some() {
            return;
        }
        if self.tima.0 == 0xFF {
            self.tima.1 = Some(0x4);
            self.tima.0 = 0x00;
        } else {
            self.tima.0 += 1
        }
    }

    pub fn signal(&self) -> bool {
        if (self.tac >> 2) & 0x1 == 0 {
            false
        } else {
            let obs = self.tac & 0x3;
            match obs {
                0b00 => (self.div >> 9) & 0x1 != 0,
                0b01 => (self.div >> 3) & 0x1 != 0,
                0b10 => (self.div >> 5) & 0x1 != 0,
                0b11 => (self.div >> 7) & 0x1 != 0,
                _ => unreachable!(),
            }
        }
    }

    pub fn write(&mut self, addr: u16, val: u8) {
        fn div(timer: &mut Timer) {
            let sig = timer.signal();
            timer.div = 0x0;
            if (sig, timer.signal()) == (true, false) {
                timer.inc_tima();
            }
        }

        fn tac(timer: &mut Timer, val: u8) {
            let sig = timer.signal();
            timer.tac = val & 0x07;
            if (sig, timer.signal()) == (true, false) {
                timer.inc_tima();
            }
        }

        match addr {
            0xFF04 => div(self),
            0xFF05 if !self.tima.2 => self.tima = (val, None, self.tima.2),
            0xFF05 if self.tima.2 => (),
            0xFF06 => {
                self.tma = val;
                if self.tima.2 {
                    self.tima.0 = val
                }
            }
            0xFF07 => tac(self, val),
            _ => unreachable!(),
        }
    }
}
