use crate::{bus::joy::Button, cartridge::Cartridge, cpu::Cpu};
use eframe::egui::Key;
use std::{
    collections::{BTreeSet, VecDeque},
    path::{Path, PathBuf},
};
use ux::u2;

pub const SERIAL_HISTORY_LIMIT: usize = 64 * 1024;

pub const CLOCK_HZ: f64 = 4_194_304.0;
pub const FRAME_CYCLES: u64 = 70_224;

pub const SPEEDS: [f64; 17] = [
    0.01, 0.25, 0.50, 0.75, 1.00, 1.25, 1.50, 1.75, 2.00, 2.25, 2.50, 2.75, 3.00, 3.25, 3.50, 3.75,
    4.00,
];

pub fn speed_label(speed: f64) -> String {
    format!("{}x", speed)
}

pub fn cycle_budget(elapsed: f64, speed: f64) -> f64 {
    elapsed * CLOCK_HZ * speed
}

pub const JOYPAD_BUTTONS: [Button; 8] = [
    Button::Right,
    Button::Left,
    Button::Up,
    Button::Down,
    Button::A,
    Button::B,
    Button::Select,
    Button::Start,
];

const SUPPORTED_KEYS: [Key; 44] = [
    Key::ArrowRight,
    Key::ArrowLeft,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::Space,
    Key::Enter,
    Key::Backspace,
    Key::Tab,
    Key::Num0,
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
    Key::Num7,
    Key::Num8,
    Key::Num9,
    Key::A,
    Key::B,
    Key::C,
    Key::D,
    Key::E,
    Key::F,
    Key::G,
    Key::H,
    Key::I,
    Key::J,
    Key::K,
    Key::L,
    Key::M,
    Key::N,
    Key::O,
    Key::P,
    Key::Q,
    Key::R,
    Key::S,
    Key::T,
    Key::U,
    Key::V,
    Key::W,
    Key::X,
    Key::Y,
    Key::Z,
];

pub fn button_name(button: Button) -> &'static str {
    match button {
        Button::Right => "Right",
        Button::Left => "Left",
        Button::Up => "Up",
        Button::Down => "Down",
        Button::A => "A",
        Button::B => "B",
        Button::Select => "Select",
        Button::Start => "Start",
    }
}

pub fn button_short_name(button: Button) -> &'static str {
    match button {
        Button::Right => "→",
        Button::Left => "←",
        Button::Up => "↑",
        Button::Down => "↓",
        Button::A => "A",
        Button::B => "B",
        Button::Select => "SEL",
        Button::Start => "STA",
    }
}

pub fn default_binding(button: Button) -> Key {
    match button {
        Button::Right => Key::ArrowRight,
        Button::Left => Key::ArrowLeft,
        Button::Up => Key::ArrowUp,
        Button::Down => Key::ArrowDown,
        Button::A => Key::Z,
        Button::B => Key::X,
        Button::Select => Key::Backspace,
        Button::Start => Key::Enter,
    }
}

pub fn key_label(key: Key) -> String {
    match key {
        Key::ArrowRight => "→".into(),
        Key::ArrowLeft => "←".into(),
        Key::ArrowUp => "↑".into(),
        Key::ArrowDown => "↓".into(),
        Key::Space => "Space".into(),
        Key::Enter => "Enter".into(),
        Key::Backspace => "Backspace".into(),
        Key::Tab => "Tab".into(),
        Key::Num0 => "0".into(),
        Key::Num1 => "1".into(),
        Key::Num2 => "2".into(),
        Key::Num3 => "3".into(),
        Key::Num4 => "4".into(),
        Key::Num5 => "5".into(),
        Key::Num6 => "6".into(),
        Key::Num7 => "7".into(),
        Key::Num8 => "8".into(),
        Key::Num9 => "9".into(),
        _ => format!("{key:?}"),
    }
}

#[derive(Clone)]
pub struct InputConfig {
    pub bindings: [(Button, Key); 8],
    pub pressed: [bool; 8],
    pub remapping: Option<Button>,
    blocked_key: Option<Key>,
}

impl Default for InputConfig {
    fn default() -> Self {
        Self {
            bindings: JOYPAD_BUTTONS.map(|button| (button, default_binding(button))),
            pressed: [false; 8],
            remapping: None,
            blocked_key: None,
        }
    }
}

impl InputConfig {
    pub fn supported_keys() -> &'static [Key] {
        &SUPPORTED_KEYS
    }
    fn index(button: Button) -> usize {
        JOYPAD_BUTTONS
            .iter()
            .position(|b| *b == button)
            .unwrap_or(0)
    }
    pub fn key_for(&self, button: Button) -> Key {
        self.bindings[Self::index(button)].1
    }
    pub fn set_binding(&mut self, button: Button, key: Key) {
        let index = Self::index(button);
        // Swap an existing assignment rather than mapping two buttons to one key.
        if let Some(other) = self.bindings.iter().position(|&(_, k)| k == key) {
            let old = self.bindings[index].1;
            self.bindings[other].1 = old;
        }
        self.bindings[index].1 = key;
    }
    pub fn sample(&mut self, ctx: &eframe::egui::Context) -> [(Button, bool); 8] {
        ctx.input(|i| {
            // A key used for rebinding must be released before it becomes gameplay input.
            if i.focused && self.blocked_key.is_some_and(|key| !i.key_down(key)) {
                self.blocked_key = None;
            }
            let active = i.focused
                && !i.modifiers.command
                && !i.modifiers.ctrl
                && !i.modifiers.alt
                && self.remapping.is_none();
            JOYPAD_BUTTONS.map(|b| {
                let key = self.key_for(b);
                (
                    b,
                    active && self.blocked_key != Some(key) && i.key_down(key),
                )
            })
        })
    }
    pub fn capture_binding(&mut self, ctx: &eframe::egui::Context) {
        let Some(button) = self.remapping else {
            return;
        };
        if ctx.input_mut(|i| i.focused && i.consume_key(eframe::egui::Modifiers::NONE, Key::Escape))
        {
            self.remapping = None;
        } else if let Some(key) = Self::supported_keys().iter().copied().find(|&key| {
            ctx.input(|i| {
                i.focused
                    && !i.modifiers.command
                    && !i.modifiers.ctrl
                    && !i.modifiers.alt
                    && !i.modifiers.shift
                    && i.key_pressed(key)
            })
        }) {
            ctx.input_mut(|i| {
                i.consume_key(eframe::egui::Modifiers::NONE, key);
            });
            self.set_binding(button, key);
            self.blocked_key = Some(key);
            self.remapping = None;
        }
    }
    pub fn reset_defaults(&mut self) {
        self.bindings = JOYPAD_BUTTONS.map(|b| (b, default_binding(b)));
        self.remapping = None;
        self.blocked_key = None;
    }
    pub fn is_pressed(&self, button: Button) -> bool {
        self.pressed[Self::index(button)]
    }
    pub fn set_pressed(&mut self, button: Button, pressed: bool) {
        self.pressed[Self::index(button)] = pressed;
    }
}

pub struct Controller {
    pub cpu: Cpu,
    pub rom: Option<PathBuf>,
    pub running: bool,
    pub speed: f64,
    pub cycles: u64,
    pub steps: u64,
    pub frames: u64,
    pub breakpoints: BTreeSet<u16>,
    pub message: String,
    pub serial_output: VecDeque<u8>,
    pub serial_dropped: u64,
    pub display_dirty: bool,
    pub display_frame: [[u2; 160]; 144],
    save_path: Option<PathBuf>,
    rtc_path: Option<PathBuf>,
    skip_breakpoint: Option<u16>,
    lcd_on: bool,
}
impl Default for Controller {
    fn default() -> Self {
        Self {
            cpu: Cpu::default(),
            rom: None,
            running: false,
            speed: 1.0,
            cycles: 0,
            steps: 0,
            frames: 0,
            breakpoints: BTreeSet::new(),
            message: "Open a ROM to begin".into(),
            serial_output: VecDeque::new(),
            serial_dropped: 0,
            display_dirty: true,
            display_frame: [[u2::new(0); 160]; 144],
            save_path: None,
            rtc_path: None,
            skip_breakpoint: None,
            lcd_on: false,
        }
    }
}
// Save each sidecar atomically on Unix/macOS. RAM and RTC are separate files.
fn atomic_save(
    path: &Path,
    write: impl FnOnce(&str) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let temp = PathBuf::from(name);
    let temp_str = temp.to_str().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "Non-UTF-8 save path")
    })?;
    let reservation = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    drop(reservation);
    let result = (|| {
        write(temp_str)?;
        std::fs::OpenOptions::new()
            .write(true)
            .open(&temp)?
            .sync_all()?;
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

fn load_sidecar(
    rom: &Path,
    path: &Path,
    load: impl FnOnce(&str) -> std::io::Result<()>,
) -> std::io::Result<()> {
    use std::io::{Error, ErrorKind};
    if path == rom
        || (path
            .canonicalize()
            .ok()
            .is_some_and(|p| rom.canonicalize().ok() == Some(p)))
    {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "Save path equals ROM path",
        ));
    }
    let file = path
        .to_str()
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "Non-UTF-8 save path"))?;
    match load(file) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        Err(e) => Err(Error::new(e.kind(), format!("{}: {e}", path.display()))),
        Ok(()) => Ok(()),
    }
}

impl Controller {
    pub fn save_battery_state(&mut self) -> bool {
        let result = (|| -> std::io::Result<()> {
            if let Some(path) = self.save_path.as_ref() {
                atomic_save(path, |temp| self.cpu.frontend_bus().frontend_save_ram(temp))?;
            }
            if let Some(path) = self.rtc_path.as_ref() {
                atomic_save(path, |temp| self.cpu.frontend_save_rtc(temp))?;
            }
            Ok(())
        })();
        match result {
            Ok(()) => true,
            Err(e) => {
                self.running = false;
                self.message = format!("Battery save failed: {e}");
                false
            }
        }
    }

    pub fn load(&mut self, path: &Path) -> bool {
        self.running = false;
        if !self.save_battery_state() {
            return false;
        }
        let Some(path_str) = path.to_str() else {
            self.message = "ROM load failed: Non-UTF-8 ROM path".into();
            return false;
        };
        match Cartridge::load(path_str) {
            Ok(mut cart) => {
                // The freshly loaded cartridge maps bank zero at $0147.
                let ctype = cart.read_byte(0x0147);
                let save_path = matches!(ctype, Some(0x03 | 0x06 | 0x10 | 0x13 | 0x1B | 0x1E))
                    .then(|| path.with_extension("sav"));
                let rtc_path =
                    matches!(ctype, Some(0x0F | 0x10)).then(|| path.with_extension("rtc"));
                let result = (|| -> std::io::Result<()> {
                    if let Some(save) = &save_path {
                        load_sidecar(path, save, |file| cart.load_ram(file))?;
                    }
                    if let Some(rtc) = &rtc_path {
                        load_sidecar(path, rtc, |file| cart.load_rtc(file))?;
                    }
                    Ok(())
                })();
                if let Err(e) = result {
                    self.message = format!("ROM load failed: {e}");
                    return false;
                }
                self.cpu = Cpu::frontend_load(cart);
                self.clear_serial_output();
                self.save_path = save_path;
                self.rtc_path = rtc_path;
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

    pub fn close_rom(&mut self) -> bool {
        if !self.save_battery_state() {
            return false;
        }
        let speed = self.speed;
        *self = Self::default();
        self.set_speed(speed);
        true
    }
    pub fn set_speed(&mut self, speed: f64) {
        if SPEEDS.contains(&speed) {
            self.speed = speed;
        }
    }
    pub fn sync_buttons(&mut self, states: [(Button, bool); 8]) {
        if self.rom.is_none() {
            return;
        }
        // Release first so changing keys on a shared line is deterministic.
        for (button, down) in states {
            if !down {
                self.cpu.frontend_release_button(button);
            }
        }
        for (button, down) in states {
            if down {
                self.cpu.frontend_press_button(button);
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
        self.running = true;
        self.message = "Running".into();
    }
    pub fn pause(&mut self) {
        self.running = false;
        self.message = "Paused".into();
    }
    pub fn clear_serial_output(&mut self) {
        self.serial_output.clear();
        self.serial_dropped = 0;
        let _ = self.cpu.frontend_take_serial_output();
    }
    fn collect_serial_output(&mut self) {
        let bytes = self.cpu.frontend_take_serial_output();
        for byte in bytes {
            if self.serial_output.len() == SERIAL_HISTORY_LIMIT {
                self.serial_output.pop_front();
                self.serial_dropped = self.serial_dropped.saturating_add(1);
            }
            self.serial_output.push_back(byte);
        }
    }
    fn execute(&mut self) -> Option<u8> {
        if self.rom.is_none() {
            return None;
        }
        let pc = self.cpu.frontend_pc();
        let was_stopped = self.cpu.frontend_status().2;
        let result = self.cpu.frontend_step();
        self.collect_serial_output();
        match result {
            Ok(cycles) if cycles > 0 => {
                self.cycles += u64::from(cycles);
                self.steps += 1;
                let lcd_on = self.cpu.frontend_bus().ppu.lcdc.0 & 0x80 != 0;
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
                    self.message = "STOP — waiting for Joypad".into();
                } else if was_stopped {
                    self.message = if self.running { "Running" } else { "Paused" }.into();
                }
                Some(cycles)
            }
            Ok(_) => {
                if self.cpu.frontend_status().2 {
                    self.message = "STOP — waiting for Joypad".into();
                } else {
                    self.running = false;
                    self.message = "CPU returned zero cycles".into();
                }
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
        self.run_budget_inner(budget, None)
    }
    pub fn run_budget_timed(&mut self, budget: u64, duration: std::time::Duration) -> u64 {
        self.run_budget_inner(budget, Some(std::time::Instant::now() + duration))
    }
    fn run_budget_inner(&mut self, budget: u64, deadline: Option<std::time::Instant>) -> u64 {
        let mut used = 0;
        let mut instructions = 0u32;
        while self.running && used < budget {
            if instructions % 128 == 0 && deadline.is_some_and(|d| std::time::Instant::now() >= d) {
                break;
            }
            instructions = instructions.wrapping_add(1);
            // A sleeping CPU has not reached its next instruction yet.
            if self.cpu.frontend_status().2
                && self.cpu.frontend_bus().read_byte(0xFF00).unwrap_or(0xFF) & 0x0F == 0x0F
            {
                self.message = "STOP — waiting for Joypad".into();
                break;
            }
            if self.check_breakpoint() {
                break;
            }
            match self.execute() {
                Some(c) => {
                    used += u64::from(c);
                    if self.cpu.frontend_status().2 {
                        break;
                    }
                }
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

    fn serial_fixture(path: &Path) {
        let mut rom = vec![0; 0x8000];
        // Send 'A', then loop forever while serial hardware advances.
        let program = [
            0x3E, 0x41, 0xEA, 0x01, 0xFF, 0x3E, 0x81, 0xEA, 0x02, 0xFF, 0x18, 0xFE,
        ];
        rom[0x100..0x100 + program.len()].copy_from_slice(&program);
        std::fs::write(path, rom).unwrap();
    }

    #[test]
    fn frontend_serial_capture_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("serial.gb");
        serial_fixture(&path);
        let mut core = Controller::default();
        assert!(core.load(&path));
        core.run();
        core.run_budget(5000);
        assert_eq!(core.serial_output.iter().copied().collect::<Vec<_>>(), b"A");
        core.run_budget(5000);
        assert_eq!(core.serial_output.len(), 1);
        core.clear_serial_output();
        assert!(core.serial_output.is_empty());
        core.run_budget(5000);
        assert!(core.serial_output.is_empty());
    }

    #[test]
    fn frontend_serial_reset_and_failed_load() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("serial.gb");
        serial_fixture(&path);
        let mut core = Controller::default();
        assert!(core.load(&path));
        core.run();
        core.run_budget(5000);
        assert_eq!(core.serial_output.len(), 1);
        assert!(!core.load(&dir.path().join("missing.gb")));
        assert_eq!(core.serial_output.len(), 1);
        core.reset();
        assert!(core.serial_output.is_empty());
        core.run();
        core.run_budget(5000);
        assert_eq!(core.serial_output.len(), 1);
        assert!(core.close_rom());
        assert!(core.serial_output.is_empty());
    }

    #[test]
    fn frontend_expired_budget_yields_without_advancing() {
        let mut core = demo();
        core.run();
        assert_eq!(core.run_budget_timed(100_000, std::time::Duration::ZERO), 0);
        assert_eq!(core.cycles, 0);
        assert!(core.running);
        assert!(core.run_budget(1) > 0);
    }

    #[test]
    fn frontend_key_binding_swaps_duplicates_and_resets() {
        let mut input = InputConfig::default();
        input.set_binding(Button::A, Key::X);
        assert_eq!(input.key_for(Button::A), Key::X);
        assert_eq!(input.key_for(Button::B), Key::Z);
        input.set_binding(Button::Start, Key::Space);
        assert_eq!(input.key_for(Button::Start), Key::Space);
        input.reset_defaults();
        for b in JOYPAD_BUTTONS {
            assert_eq!(input.key_for(b), default_binding(b));
        }
    }

    #[test]
    fn frontend_joypad_visualizer_tracks_each_button() {
        let mut input = InputConfig::default();
        for button in JOYPAD_BUTTONS {
            input.set_pressed(button, true);
            for other in JOYPAD_BUTTONS {
                assert_eq!(input.is_pressed(other), button == other);
            }
            input.set_pressed(button, false);
        }
    }

    fn battery_fixture(path: &Path, ctype: u8) {
        let mut rom = vec![0; 0x8000];
        rom[0x147] = ctype;
        rom[0x149] = 2;
        // Enable RAM, then write $42 to $A000.
        rom[0x100..0x10A]
            .copy_from_slice(&[0x3E, 0x0A, 0xEA, 0x00, 0x00, 0x3E, 0x42, 0xEA, 0x00, 0xA0]);
        std::fs::write(path, rom).unwrap();
    }

    #[test]
    fn frontend_battery_ram_reset_and_close() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.gb");
        battery_fixture(&path, 3);
        let mut core = Controller::default();
        assert!(core.load(&path), "{}", core.message);
        for _ in 0..4 {
            core.step();
        }
        assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(0x42));
        core.reset();
        assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(0xFF));
        for _ in 0..2 {
            core.step();
        }
        assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(0x42));
        assert!(core.close_rom());
        assert!(core.rom.is_none());
        assert_eq!(std::fs::read(path.with_extension("sav")).unwrap()[0], 0x42);
    }

    #[test]
    fn frontend_non_battery_ram_is_not_saved() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.gb");
        battery_fixture(&path, 2);
        let mut core = Controller::default();
        assert!(core.load(&path));
        for _ in 0..4 {
            core.step();
        }
        assert!(core.close_rom());
        assert!(!path.with_extension("sav").exists());
    }

    #[test]
    fn frontend_invalid_save_does_not_replace_cartridge() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.gb");
        let bad = dir.path().join("bad.gb");
        battery_fixture(&path, 3);
        battery_fixture(&bad, 3);
        std::fs::write(bad.with_extension("sav"), [1]).unwrap();
        let mut core = Controller::default();
        assert!(core.load(&path));
        for _ in 0..4 {
            core.step();
        }
        assert!(!core.load(&bad));
        assert_eq!(core.rom.as_deref(), Some(path.as_path()));
        assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(0x42));
        assert_eq!(std::fs::read(bad.with_extension("sav")).unwrap(), vec![1]);
    }

    #[test]
    fn frontend_failed_save_keeps_cartridge() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.gb");
        battery_fixture(&path, 3);
        let mut core = Controller::default();
        assert!(core.load(&path));
        for _ in 0..4 {
            core.step();
        }
        std::fs::create_dir(path.with_extension("sav")).unwrap();
        assert!(!core.close_rom());
        assert_eq!(core.rom.as_deref(), Some(path.as_path()));
        assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(0x42));
    }

    fn rtc_fixture(path: &Path, ctype: u8) {
        let mut rom = vec![0; 0x8000];
        rom[0x147] = ctype;
        rom[0x149] = if matches!(ctype, 0x10 | 0x12 | 0x13) {
            2
        } else {
            0
        };
        // Enable, halt, select seconds, write 42, then latch.
        let program = [
            0x3E, 0x0A, 0xEA, 0x00, 0x00, 0x3E, 0x0C, 0xEA, 0x00, 0x40, 0x3E, 0x40, 0xEA, 0x00,
            0xA0, 0x3E, 0x08, 0xEA, 0x00, 0x40, 0x3E, 42, 0xEA, 0x00, 0xA0, 0x3E, 0, 0xEA, 0x00,
            0x60, 0x3E, 1, 0xEA, 0x00, 0x60,
        ];
        rom[0x100..0x100 + program.len()].copy_from_slice(&program);
        std::fs::write(path, rom).unwrap();
    }

    #[test]
    fn frontend_mbc3_sidecar_types() {
        let dir = tempfile::tempdir().unwrap();
        for (ctype, ram, rtc) in [
            (0x0F, false, true),
            (0x10, true, true),
            (0x11, false, false),
            (0x12, false, false),
            (0x13, true, false),
        ] {
            let path = dir.path().join(format!("{ctype:02x}.gb"));
            rtc_fixture(&path, ctype);
            let mut core = Controller::default();
            assert!(core.load(&path), "{}", core.message);
            assert!(core.close_rom(), "{}", core.message);
            assert_eq!(path.with_extension("sav").exists(), ram);
            assert_eq!(path.with_extension("rtc").exists(), rtc);
        }
    }

    #[test]
    fn frontend_rtc_reset_and_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.gb");
        rtc_fixture(&path, 0x0F);
        let mut core = Controller::default();
        assert!(core.load(&path));
        for _ in 0..14 {
            core.step();
        }
        assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(42));
        core.reset();
        assert_eq!(std::fs::read(path.with_extension("rtc")).unwrap()[0], 42);
        assert!(core.close_rom());
        assert!(core.load(&path));
        // Enable, halt, select seconds, without writing new seconds.
        for _ in 0..8 {
            core.step();
        }
        assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(42));
    }

    #[test]
    fn frontend_invalid_rtc_keeps_cartridge() {
        let dir = tempfile::tempdir().unwrap();
        let good = dir.path().join("good.gb");
        let bad = dir.path().join("bad.gb");
        rtc_fixture(&good, 0x0F);
        rtc_fixture(&bad, 0x10);
        std::fs::write(bad.with_extension("rtc"), [1]).unwrap();
        let mut core = Controller::default();
        assert!(core.load(&good));
        assert!(!core.load(&bad));
        assert_eq!(core.rom.as_deref(), Some(good.as_path()));
        assert_eq!(std::fs::read(bad.with_extension("rtc")).unwrap(), vec![1]);
    }

    #[test]
    fn frontend_failed_rtc_save_keeps_cartridge() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("game.gb");
        rtc_fixture(&path, 0x10);
        let mut core = Controller::default();
        assert!(core.load(&path));
        for _ in 0..14 {
            core.step();
        }
        std::fs::create_dir(path.with_extension("rtc")).unwrap();
        assert!(!core.close_rom());
        assert_eq!(core.rom.as_deref(), Some(path.as_path()));
        assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(42));
    }

    #[test]
    fn frontend_mbc3_battery_ram_reset() {
        let dir = tempfile::tempdir().unwrap();
        for ctype in [0x10, 0x13] {
            let path = dir.path().join(format!("{ctype:02x}.gb"));
            battery_fixture(&path, ctype);
            let mut core = Controller::default();
            assert!(core.load(&path));
            for _ in 0..4 {
                core.step();
            }
            core.reset();
            for _ in 0..2 {
                core.step();
            }
            assert_eq!(core.cpu.frontend_bus().read_byte(0xA000), Some(0x42));
            assert!(core.close_rom());
        }
    }

    fn demo() -> Controller {
        let mut core = Controller::default();
        let path = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/roms/frontend_demo.gb"
        ));
        assert!(core.load(path), "{}", core.message);
        core
    }

    fn stop_demo() -> Controller {
        let mut rom = vec![0u8; 32768];
        // LD A,$10; LDH ($00),A; STOP; NOP; JR -2.
        rom[0x100..0x109].copy_from_slice(&[0x3E, 0x10, 0xE0, 0x00, 0x10, 0x00, 0x00, 0x18, 0xFE]);
        let file = tempfile::NamedTempFile::new().unwrap();
        std::fs::write(file.path(), rom).unwrap();
        let mut core = Controller::default();
        assert!(core.load(file.path()), "{}", core.message);
        core
    }

    fn keys(a: bool) -> [(Button, bool); 8] {
        [
            (Button::Right, false),
            (Button::Left, false),
            (Button::Up, false),
            (Button::Down, false),
            (Button::A, a),
            (Button::B, false),
            (Button::Select, false),
            (Button::Start, false),
        ]
    }

    #[test]
    fn frontend_joypad_stop_wait_and_resume() {
        let mut core = stop_demo();
        core.run();
        core.run_budget(100);
        assert!(core.cpu.frontend_status().2);
        assert!(core.running);
        assert_eq!(core.cpu.frontend_pc(), 0x106);
        let counters = (core.cycles, core.steps, core.frames);
        assert_eq!(core.run_budget(100_000), 0);
        assert_eq!((core.cycles, core.steps, core.frames), counters);
        core.sync_buttons(keys(true));
        assert_eq!(core.run_budget(1), 4);
        assert!(!core.cpu.frontend_status().2);
        assert_eq!(core.cpu.frontend_pc(), 0x107);
        core.sync_buttons(keys(false));
        assert_eq!(core.cpu.frontend_bus().read_byte(0xFF00), Some(0xDF));
    }

    #[test]
    fn frontend_joypad_step_frame_does_not_spin_in_stop() {
        let mut core = stop_demo();
        core.step_frame();
        assert!(core.cpu.frontend_status().2);
        assert!(!core.running);
        let cycles = core.cycles;
        core.step_frame();
        assert_eq!(core.cycles, cycles);
        core.sync_buttons(keys(true));
        assert!(!core.running);
        core.step();
        assert!(!core.cpu.frontend_status().2);
        assert_eq!(core.cpu.frontend_pc(), 0x107);
    }

    #[test]
    fn frontend_speed_slider_values() {
        assert_eq!(SPEEDS[0], 0.01);
        let mut core = Controller::default();
        for (index, speed) in SPEEDS.into_iter().enumerate() {
            if index > 0 {
                assert_eq!(speed, index as f64 * 0.25);
            }
            core.set_speed(speed);
            assert_eq!(core.speed, speed);
        }
        core.set_speed(0.10);
        assert_eq!(core.speed, 4.0);
    }

    #[test]
    fn frontend_speed_budget_scales_cycles() {
        for speed in SPEEDS {
            assert_eq!(cycle_budget(0.25, speed), CLOCK_HZ * 0.25 * speed);
        }
        assert_eq!(cycle_budget(1.0, 1.0), CLOCK_HZ);
    }

    #[test]
    fn frontend_speed_selection_and_reset() {
        let mut core = demo();
        assert_eq!(core.speed, 1.0);
        core.set_speed(0.25);
        core.set_speed(f64::NAN);
        core.set_speed(0.0);
        assert_eq!(core.speed, 0.25);
        core.step();
        assert_eq!(core.cycles, 16);
        core.reset();
        assert_eq!(core.speed, 0.25);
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
