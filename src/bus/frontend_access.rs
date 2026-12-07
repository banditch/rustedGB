use super::Bus;
use crate::cartridge::Cartridge;

impl Bus {
    pub(crate) fn frontend_save_ram(&self, path: &str) -> std::io::Result<()> {
        self.car.save_ram(path)
    }

    pub(crate) fn frontend_save_rtc(&mut self, path: &str) -> std::io::Result<()> {
        self.car.save_rtc(path)
    }

    pub(crate) fn install_cartridge(&mut self, mut cartridge: Cartridge) {
        cartridge.use_rtc_cycle_clock();
        self.car = cartridge;
    }
}
