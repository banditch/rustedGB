use super::Bus;
use crate::cartridge::Cartridge;

impl Bus {
    pub(crate) fn install_cartridge(&mut self, cartridge: Cartridge) {
        self.car = cartridge;
    }
}
