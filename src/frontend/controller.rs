use crate::{cartridge::Cartridge, cpu::Cpu};
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
use ux::u2;

pub const CLOCK_HZ: f64 = 4_194_304.0;
pub const FRAME_CYCLES: u64 = 70_224;

pub struct Controller {
    pub cpu: Cpu,
    pub rom: Option<PathBuf>,
    pub running: bool,
    pub cycles: u64,
    pub steps: u64,
    pub frames: u64,
    pub breakpoints: BTreeSet<u16>,
    pub message: String,
    pub display_dirty: bool,
    pub display_frame: [[u2; 160]; 144],
    skip_breakpoint: Option<u16>,
    lcd_on: bool,
}
impl Default for Controller {
    fn default() -> Self {
        Self {
            cpu: Cpu::default(),
            rom: None,
            running: false,
            cycles: 0,
            steps: 0,
            frames: 0,
            breakpoints: BTreeSet::new(),
            message: "Open a ROM to begin".into(),
            display_dirty: true,
            display_frame: [[u2::new(0); 160]; 144],
            skip_breakpoint: None,
            lcd_on: false,
        }
    }
}
impl Controller {
    pub fn load(&mut self, path: &Path) -> bool {
        self.running = false;
        let Some(path_str) = path.to_str() else {
            self.message = "Non-UTF-8 ROM path is unsupported by Cartridge::load".into();
            return false;
        };
        match Cartridge::load(path_str) {
            Ok(cart) => {
                self.cpu = Cpu::frontend_load(cart);
                self.rom = Some(path.to_owned());
                self.cycles = 0;
                self.steps = 0;
                self.frames = 0;
                self.display_dirty = true;
                self.skip_breakpoint = None;
                self.lcd_on = false;
                self.display_frame = [[u2::new(0); 160]; 144];
                self.message = "ROM loaded — paused".into();
                true
            }
            Err(e) => {
                self.message = format!("ROM load failed: {e}");
                false
            }
        }
    }
    pub fn reset(&mut self) {
        if let Some(path) = self.rom.clone() {
            self.load(&path);
        }
    }
    pub fn run(&mut self) {
        if self.rom.is_none() {
            return;
        }
        if self.cpu.frontend_status().2 {
            self.message = "CPU is stopped; reset to restart (Joypad not implemented)".into();
            return;
        }
        self.running = true;
        self.message = "Running".into();
    }
    pub fn pause(&mut self) {
        self.running = false;
        self.message = "Paused".into();
    }
    fn execute(&mut self) -> Option<u8> {
        if self.rom.is_none() {
            return None;
        }
        if self.cpu.frontend_status().2 {
            self.running = false;
            self.message = "CPU stopped (Joypad not implemented)".into();
            return None;
        }
        let pc = self.cpu.frontend_pc();
        match self.cpu.frontend_step() {
            Ok(cycles) if cycles > 0 => {
                self.cycles += u64::from(cycles);
                self.steps += 1;
                let lcd_on = self.cpu.frontend_bus().ppu.lcdc & 0x80 != 0;
                if lcd_on != self.lcd_on {
                    self.display_dirty = true;
                    self.lcd_on = lcd_on;
                    self.display_frame = [[u2::new(0); 160]; 144];
                }
                if self.cpu.frontend_frame_ready() {
                    self.frames += 1;
                    self.display_dirty = true;
                    self.display_frame = *self.cpu.frontend_bus().ppu.get_framebuffer();
                }
                if self.cpu.frontend_status().2 {
                    self.running = false;
                    self.message = "CPU stopped (Joypad not implemented)".into();
                }
                Some(cycles)
            }
            Ok(_) => {
                self.running = false;
                self.message = "CPU returned zero cycles".into();
                None
            }
            Err(e) => {
                self.running = false;
                self.message = format!("CPU error at ${pc:04X}: {e}");
                None
            }
        }
    }
    fn check_breakpoint(&mut self) -> bool {
        let pc = self.cpu.frontend_pc();
        let skip = self.skip_breakpoint.take() == Some(pc);
        if !skip && self.breakpoints.contains(&pc) {
            self.running = false;
            self.skip_breakpoint = Some(pc);
            self.message = format!("Breakpoint at ${pc:04X}");
            true
        } else {
            false
        }
    }
    pub fn run_budget(&mut self, budget: u64) -> u64 {
        let mut used = 0;
        while self.running && used < budget {
            if self.check_breakpoint() {
                break;
            }
            match self.execute() {
                Some(c) => used += u64::from(c),
                None => break,
            }
        }
        used
    }
    pub fn step(&mut self) {
        self.pause();
        self.skip_breakpoint = None;
        self.execute();
    }
    pub fn step_frame(&mut self) {
        self.pause();
        self.skip_breakpoint = Some(self.cpu.frontend_pc());
        let frame = self.frames;
        let start = self.cycles;
        while self.frames == frame && self.cycles - start < FRAME_CYCLES * 2 {
            if self.check_breakpoint() || self.execute().is_none() {
                return;
            }
        }
        if self.frames == frame {
            self.message = "No completed frame within two frame periods (LCD may be off)".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo() -> Controller {
        let mut core = Controller::default();
        let path = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/roms/frontend_demo.gb"
        ));
        assert!(core.load(path), "{}", core.message);
        core
    }

    #[test]
    fn frontend_load_and_single_step() {
        let mut core = demo();
        assert_eq!(core.cpu.frontend_pc(), 0x0100);
        assert_eq!(core.cpu.frontend_sp(), 0xFFFE);
        assert!(!core.running);
        core.step();
        assert_eq!(core.cpu.frontend_pc(), 0x0150);
        assert_eq!(core.steps, 1);
        assert_eq!(core.cycles, 16);
    }

    #[test]
    fn frontend_breakpoint_and_resume() {
        let mut core = demo();
        core.breakpoints.insert(0x0100);
        core.run();
        assert_eq!(core.run_budget(100), 0);
        assert!(!core.running);
        core.run();
        core.run_budget(1);
        assert_eq!(core.cpu.frontend_pc(), 0x0150);
        assert_eq!(core.steps, 1);
    }

    #[test]
    fn frontend_completed_frame() {
        let mut core = demo();
        core.step_frame();
        assert_eq!(core.frames, 1, "{}", core.message);
        assert!(!core.running);
        assert_eq!(
            &core.display_frame[0][..8],
            &[0, 1, 2, 3, 0, 1, 2, 3].map(u2::new)
        );
        assert_eq!(core.display_frame[143][159], u2::new(2));
    }

    #[test]
    fn frontend_reset_preserves_breakpoints() {
        let mut core = demo();
        core.breakpoints.insert(0x0150);
        core.step();
        core.reset();
        assert_eq!(core.cpu.frontend_pc(), 0x0100);
        assert_eq!(core.cycles, 0);
        assert_eq!(core.frames, 0);
        assert!(core.breakpoints.contains(&0x0150));
    }
}
