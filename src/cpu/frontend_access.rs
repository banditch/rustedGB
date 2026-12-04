use super::Cpu;
use crate::{
    bus::{Bus, joy::Button},
    cartridge::Cartridge,
};
use std::io;
use ux::u3;

impl Cpu {
    pub(crate) fn frontend_load(car: Cartridge) -> Self {
        Cpu::post_boot_dmg(car)
    }
    pub(crate) fn frontend_press_button(&mut self, button: Button) {
        self.bus.press_button(button);
    }
    pub(crate) fn frontend_release_button(&mut self, button: Button) {
        self.bus.release_button(button);
    }
    pub(crate) fn frontend_step(&mut self) -> io::Result<u8> {
        self.step()
    }
    pub(crate) fn frontend_bus(&self) -> &Bus {
        &self.bus
    }
    pub(crate) fn frontend_save_rtc(&mut self, path: &str) -> io::Result<()> {
        self.bus.frontend_save_rtc(path)
    }
    pub(crate) fn frontend_take_serial_output(&mut self) -> Vec<u8> {
        self.bus.serial.take_output()
    }
    pub(crate) fn frontend_take_audio(&mut self) -> Vec<f32> {
        self.bus.apu.take_samples()
    }
    pub(crate) fn frontend_frame_ready(&mut self) -> bool {
        self.bus.ppu.take_frame_ready()
    }
    pub(crate) fn frontend_pc(&self) -> u16 {
        self.pc
    }
    pub(crate) fn frontend_sp(&self) -> u16 {
        self.sp
    }
    pub(crate) fn frontend_pairs(&self) -> [u16; 4] {
        [0, 2, 4, 6].map(|i| self.reg.get_pair(u3::new(i)))
    }
    pub(crate) fn frontend_status(&self) -> (bool, bool, bool) {
        (self.ime.0, self.halted.0, self.stopped)
    }
}
