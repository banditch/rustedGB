use ux::u4;

use crate::bus::PostBootDmg;

#[derive(Debug)]
pub struct Joypad {
    select: u8,
    directions: u4,
    buttons: u4,
}

impl Default for Joypad {
    fn default() -> Self {
        Joypad {
            select: 0x30,
            directions: u4::new(0xF),
            buttons: u4::new(0xF),
        }
    }
}

impl PostBootDmg for Joypad {
    fn post() -> Self {
        Joypad {
            select: 0b00000000,
            directions: u4::new(0b1111),
            buttons: u4::new(0b1111),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    Right,
    Left,
    Up,
    Down,
    A,
    B,
    Select,
    Start,
}

impl Joypad {
    pub fn read(&self) -> u8 {
        match self.select & 0x30 {
            0x30 => 0xFF,
            0x20 => 0xE0 | u8::from(self.directions),
            0x10 => 0xD0 | u8::from(self.buttons),
            0x00 => 0xC0 | (u8::from(self.buttons) & u8::from(self.directions)),
            _ => unreachable!(),
        }
    }

    pub fn write(&mut self, value: u8) -> bool {
        let before = self.read();
        self.select = value & 0x30;
        before & 0xF & !self.read() & 0xF != 0
    }

    pub fn press(&mut self, button: Button) -> bool {
        let before = self.read();

        match button {
            Button::Right => self.directions &= !u4::new(0x1),
            Button::Left => self.directions &= !u4::new(0x2),
            Button::Up => self.directions &= !u4::new(0x4),
            Button::Down => self.directions &= !u4::new(0x8),
            Button::A => self.buttons &= !u4::new(0x1),
            Button::B => self.buttons &= !u4::new(0x2),
            Button::Select => self.buttons &= !u4::new(0x4),
            Button::Start => self.buttons &= !u4::new(0x8),
        }

        before & 0xF & !self.read() & 0xF != 0
    }

    pub fn release(&mut self, button: Button) {
        match button {
            Button::Right => self.directions |= u4::new(0x1),
            Button::Left => self.directions |= u4::new(0x2),
            Button::Up => self.directions |= u4::new(0x4),
            Button::Down => self.directions |= u4::new(0x8),
            Button::A => self.buttons |= u4::new(0x1),
            Button::B => self.buttons |= u4::new(0x2),
            Button::Select => self.buttons |= u4::new(0x4),
            Button::Start => self.buttons |= u4::new(0x8),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bus/joy.rs"]
mod joy;
