mod disassembly;
mod graphics;
mod inspectors;
mod memory;
mod processor;

use super::controller::Controller;
pub(super) use disassembly::disassembly;
pub(super) use inspectors::inspectors;
pub(super) use memory::memory;
pub(super) use processor::processor;

pub(super) fn hex_input(text: &str) -> Option<u16> {
    let t = text.trim();
    let t = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .or_else(|| t.strip_prefix('$'))
        .unwrap_or(t);
    u16::from_str_radix(t, 16).ok()
}
pub(super) fn byte(core: &Controller, addr: u16) -> String {
    core.cpu
        .frontend_bus()
        .read_byte(addr)
        .map(|v| format!("{v:02X}"))
        .unwrap_or_else(|| "--".into())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_hex() {
        assert_eq!(hex_input("0xFFFF"), Some(65535));
        assert_eq!(hex_input("$0150"), Some(0x150));
        assert_eq!(hex_input("10000"), None);
    }
}
