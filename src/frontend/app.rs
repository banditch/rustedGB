use super::{
    controller::{
        CLOCK_HZ, Controller, InputConfig, JOYPAD_BUTTONS, SPEEDS, cycle_budget, speed_label,
    },
    menu::Action,
    panels::DebuggerPanels,
    video,
};
use eframe::egui::{self, Color32, TextureHandle, TextureOptions};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

fn debugger_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("rustedgb-debugger")
}
fn joypad_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("rustedgb-joypad")
}

fn serial_id() -> egui::ViewportId {
    egui::ViewportId::from_hash_of("rustedgb-serial")
}

struct Session {
    core: Controller,
    debugger_open: bool,
    input_open: bool,
    serial_open: bool,
    serial_console: super::serial_console::SerialConsole,
    panels: DebuggerPanels,
    texture: TextureHandle,
    last_update: Instant,
    cycle_credit: f64,
    sample_start: Instant,
    sample_cycles: u64,
    sample_frames: u64,
    measured_speed: f64,
    measured_fps: f64,
    input: InputConfig,
    child_keys: [(crate::bus::joy::Button, bool); 8],
    pending_actions: Vec<Action>,
    last_joy_registers: (u8, u8),
    last_joy_refresh: Instant,
    audio_epoch: u64,
}

pub struct App {
    audio: Option<super::audio::AudioOutput>,
    audio_epoch: u64,
    session: Arc<Mutex<Session>>,
    #[cfg(target_os = "macos")]
    native_menu: Option<super::menu::NativeMenu>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::light());
        let core = Controller::default();
        let texture = cc.egui_ctx.load_texture(
            "lcd",
            video::framebuffer_image(&core.display_frame),
            TextureOptions::NEAREST,
        );
        #[cfg(target_os = "macos")]
        let native_menu = super::menu::NativeMenu::new()
            .map_err(|e| eprintln!("Native menu unavailable: {e}"))
            .ok();
        let session = Session {
            core,
            debugger_open: false,
            input_open: false,
            serial_open: false,
            serial_console: super::serial_console::SerialConsole::default(),
            panels: DebuggerPanels::default(),
            texture,
            last_update: Instant::now(),
            cycle_credit: 0.0,
            sample_start: Instant::now(),
            sample_cycles: 0,
            sample_frames: 0,
            measured_speed: 0.0,
            measured_fps: 0.0,
            input: InputConfig::default(),
            child_keys: JOYPAD_BUTTONS.map(|b| (b, false)),
            pending_actions: Vec::new(),
            last_joy_registers: (0xFF, 0),
            last_joy_refresh: Instant::now(),
            audio_epoch: 0,
        };
        Self {
            audio: super::audio::AudioOutput::new()
                .map_err(|e| eprintln!("Audio unavailable: {e}"))
                .ok(),
            audio_epoch: 0,
            session: Arc::new(Mutex::new(session)),
            #[cfg(target_os = "macos")]
            native_menu,
        }
    }
    fn fallback_menu(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            self.native_menu.is_none()
        }
        #[cfg(not(target_os = "macos"))]
        {
            true
        }
    }
}
impl Session {
    fn reset_measurement(&mut self) {
        self.sample_start = Instant::now();
        self.sample_cycles = self.core.cycles;
        self.sample_frames = self.core.frames;
        self.measured_speed = 0.0;
        self.measured_fps = 0.0;
    }
    fn action(&mut self, action: Action, ctx: &egui::Context) {
        if self.debugger_open {
            ctx.request_repaint_of(debugger_id());
        }
        if self.input_open {
            ctx.request_repaint_of(joypad_id());
        }
        if self.serial_open {
            ctx.request_repaint_of(serial_id());
        }
        if matches!(
            &action,
            Action::Open
                | Action::Close
                | Action::Pause
                | Action::Speed(_)
                | Action::Step
                | Action::StepFrame
                | Action::Reset
                | Action::Quit
        ) {
            self.audio_epoch = self.audio_epoch.wrapping_add(1);
            let _ = self.core.cpu.frontend_take_audio();
        }
        match action {
            Action::Open => {
                self.core.pause();
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Game Boy ROM", &["gb", "gbc", "bin"])
                    .pick_file()
                {
                    if self.core.load(&path) {
                        self.core.run();
                    }
                }
                self.last_update = Instant::now();
                self.cycle_credit = 0.0;
                self.reset_measurement();
            }
            Action::Close => {
                self.core.close_rom();
                self.cycle_credit = 0.0;
                self.reset_measurement();
            }
            Action::Run => {
                if !self.core.running {
                    let _ = self.core.cpu.frontend_take_audio();
                    self.last_update = Instant::now();
                    self.cycle_credit = 0.0;
                    self.reset_measurement();
                }
                self.core.run();
            }
            Action::Pause => {
                self.core.pause();
                self.cycle_credit = 0.0;
                self.reset_measurement();
            }
            Action::Speed(speed) => {
                self.core.set_speed(speed);
                self.last_update = Instant::now();
                self.cycle_credit = 0.0;
                self.reset_measurement();
            }
            Action::Step => {
                self.core.step();
                self.reset_measurement();
            }
            Action::StepFrame => {
                self.core.step_frame();
                self.reset_measurement();
            }
            Action::Reset => {
                self.core.reset();
                self.cycle_credit = 0.0;
                self.reset_measurement();
            }
            Action::Debug => self.debugger_open = true,
            Action::Input => self.input_open = true,
            Action::Serial => self.serial_open = true,
            Action::Quit => {
                if self.core.save_battery_state() {
                    self.core.running = false;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    rfd::MessageDialog::new()
                        .set_title("Battery save failed")
                        .set_description(&self.core.message)
                        .show();
                }
            }
        }
    }
    fn update_root(&mut self, ctx: &egui::Context, fallback_menu: bool, audio_budget: Option<u64>) {
        let actions = std::mem::take(&mut self.pending_actions);
        let changed = !actions.is_empty();
        for action in actions {
            self.action(action, ctx);
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) {
            self.debugger_open = true;
        }
        if fallback_menu {
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O)) {
                self.action(Action::Open, ctx);
            }
            if let Some(action) = super::menu::execution_shortcut(ctx) {
                self.action(action, ctx);
            }
        }
        let mut states = self.input.sample(ctx);
        let game_focused = ctx.input(|i| i.focused);
        // Read focus directly from viewport metadata so a closed/background child
        // cannot keep a stale button pressed while waiting for its next paint.
        let child_focused = self.input_open
            && ctx.input(|i| {
                i.raw
                    .viewports
                    .get(&joypad_id())
                    .and_then(|v| v.focused)
                    .unwrap_or(false)
            });
        if child_focused && !game_focused {
            states = self.child_keys;
        }
        if self.input.remapping.is_some() {
            states = JOYPAD_BUTTONS.map(|b| (b, false));
        }
        let previous = self.input.pressed;
        let old_p1 = self.core.cpu.frontend_bus().read_byte(0xFF00);
        for (button, down) in states {
            self.input.set_pressed(button, down);
        }
        self.core.sync_buttons(states);
        if self.input_open
            && (previous != self.input.pressed
                || old_p1 != self.core.cpu.frontend_bus().read_byte(0xFF00))
        {
            ctx.request_repaint_of(joypad_id());
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_update).as_secs_f64().min(0.05);
        self.last_update = now;
        let was_running = self.core.running;
        let was_stopped = self.core.cpu.frontend_status().2;
        if self.core.running {
            self.cycle_credit = (self.cycle_credit + cycle_budget(elapsed, self.core.speed))
                .min(cycle_budget(0.05, self.core.speed));
            let mut budget = self.cycle_credit.max(0.0) as u64;
            if self.core.speed == 1.0 {
                if let Some(limit) = audio_budget {
                    budget = budget.min(limit);
                }
            }
            let used = self.core.run_budget_timed(budget, Duration::from_millis(8));
            self.cycle_credit -= used as f64;
            // STOP is a wall-clock wait, not outstanding emulation work.
            if self.core.cpu.frontend_status().2 || !self.core.running {
                self.cycle_credit = 0.0;
            }
        } else {
            self.cycle_credit = 0.0;
        }
        // Measure emulated cycles and completed frames against real elapsed time.
        if !self.core.running {
            self.reset_measurement();
        } else {
            let seconds = self.sample_start.elapsed().as_secs_f64();
            // A longer sample at low speed makes completed-frame measurements useful.
            let interval = if self.core.speed <= 0.01 { 5.0 } else { 1.0 };
            if seconds >= interval {
                self.measured_speed =
                    self.core.cycles.saturating_sub(self.sample_cycles) as f64 / seconds / CLOCK_HZ;
                self.measured_fps =
                    self.core.frames.saturating_sub(self.sample_frames) as f64 / seconds;
                self.sample_start = Instant::now();
                self.sample_cycles = self.core.cycles;
                self.sample_frames = self.core.frames;
            }
        }
        if self.core.display_dirty {
            let image = video::framebuffer_image(&self.core.display_frame);
            self.texture.set(image, TextureOptions::NEAREST);
            self.core.display_dirty = false;
        }
        if fallback_menu {
            egui::TopBottomPanel::top("fallback_menu").show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    for (title, action) in [
                        ("Open ROM", Action::Open),
                        ("Close", Action::Close),
                        ("Run", Action::Run),
                        ("Pause", Action::Pause),
                        ("Reset", Action::Reset),
                        ("Debugger", Action::Debug),
                        ("Joypad", Action::Input),
                        ("Serial", Action::Serial),
                    ] {
                        if ui.button(title).clicked() {
                            self.action(action, ctx);
                        }
                    }
                    ui.menu_button(format!("Speed {}", speed_label(self.core.speed)), |ui| {
                        for speed in SPEEDS {
                            if ui
                                .selectable_label(self.core.speed == speed, speed_label(speed))
                                .clicked()
                            {
                                self.action(Action::Speed(speed), ctx);
                                ui.close_menu();
                            }
                        }
                    });
                });
            });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(Color32::BLACK))
            .show(ctx, |ui| {
                let available = ui.available_size();
                let scale = (available.x / 160.0).min(available.y / 144.0);
                let scale = if scale >= 1.0 {
                    scale.floor()
                } else {
                    scale.max(0.01)
                };
                let size = egui::vec2(160.0 * scale, 144.0 * scale);
                let rect = egui::Rect::from_center_size(ui.max_rect().center(), size);
                ui.put(rect, egui::Image::new((self.texture.id(), size)));
                if self.core.rom.is_none()
                    || (!self.core.running && self.core.message.starts_with("CPU error"))
                    || self.core.message.starts_with("ROM load failed")
                    || self.core.message.starts_with("Battery save failed")
                {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        if self.core.rom.is_none()
                            && !self.core.message.starts_with("ROM load failed")
                            && !self.core.message.starts_with("Battery save failed")
                        {
                            "Open ROM — ⌘O"
                        } else {
                            &self.core.message
                        },
                        egui::FontId::monospace(13.0),
                        Color32::BLACK,
                    );
                }
            });
        let state_changed = changed
            || was_running != self.core.running
            || was_stopped != self.core.cpu.frontend_status().2;
        if self.debugger_open && state_changed {
            ctx.request_repaint_of(debugger_id());
        }
        if self.serial_open && state_changed {
            ctx.request_repaint_of(serial_id());
        }
        let regs = (
            self.core
                .cpu
                .frontend_bus()
                .read_byte(0xFF00)
                .unwrap_or(0xFF),
            self.core
                .cpu
                .frontend_bus()
                .read_byte(0xFF0F)
                .unwrap_or(0xFF),
        );
        // P1 and IF may change continuously in some ROMs. Sample these at a
        // modest rate rather than waking the Joypad for each CPU instruction.
        if self.input_open
            && regs != self.last_joy_registers
            && self.last_joy_refresh.elapsed() >= Duration::from_millis(100)
        {
            self.last_joy_registers = regs;
            self.last_joy_refresh = Instant::now();
            ctx.request_repaint_of(joypad_id());
        }
        let any_focused =
            ctx.input(|i| i.focused || i.raw.viewports.values().any(|v| v.focused == Some(true)));
        let running = self.core.running && !self.core.cpu.frontend_status().2;
        // The native menu uses a receiver, so retain a small idle poll.
        let interval = Duration::from_millis(if running {
            if any_focused { 16 } else { 33 }
        } else {
            100
        });
        // Account for work already performed during this update.
        ctx.request_repaint_after(
            interval
                .saturating_sub(now.elapsed())
                .max(Duration::from_millis(1)),
        );
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let fallback = self.fallback_menu();
        let (debugger_open, input_open, serial_open) = {
            let mut session = self.session.lock().expect("frontend state poisoned");
            if ctx.input(|i| i.viewport().close_requested()) {
                if session.core.save_battery_state() {
                    // Do not execute more instructions after the final save.
                    return;
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                rfd::MessageDialog::new()
                    .set_title("Battery save failed")
                    .set_description(&session.core.message)
                    .show();
            }
            #[cfg(target_os = "macos")]
            if let Some(menu) = &self.native_menu {
                session.pending_actions.extend(menu.poll());
            }
            let audio_budget = self.audio.as_ref().map(|audio| audio.cycle_budget());
            session.update_root(ctx, fallback, audio_budget);
            let samples = session.core.cpu.frontend_take_audio();
            if let Some(audio) = &mut self.audio {
                if self.audio_epoch != session.audio_epoch {
                    audio.clear();
                    self.audio_epoch = session.audio_epoch;
                }
                if session.core.running
                    && session.core.speed == 1.0
                    && !session.core.cpu.frontend_status().2
                {
                    audio.submit(samples);
                } else {
                    audio.clear();
                }
            }
            (
                session.debugger_open,
                session.input_open,
                session.serial_open,
            )
        }; // Release before registering any callback, including embedded fallback.
        if debugger_open {
            let shared = Arc::clone(&self.session);
            ctx.show_viewport_deferred(
                debugger_id(),
                egui::ViewportBuilder::default()
                    .with_title("rustedGB — Debugger")
                    .with_inner_size([1120.0, 800.0])
                    .with_min_inner_size([740.0, 520.0]),
                move |ctx, _class| {
                    let mut session = shared.lock().expect("frontend state poisoned");
                    if ctx.input(|i| i.viewport().close_requested()) {
                        session.debugger_open = false;
                        ctx.request_repaint_of(egui::ViewportId::ROOT);
                        return;
                    }
                    let shortcut = if fallback {
                        super::menu::execution_shortcut(ctx)
                    } else {
                        None
                    };
                    let Session {
                        panels,
                        core,
                        measured_speed,
                        measured_fps,
                        ..
                    } = &mut *session;
                    let action = panels
                        .show(ctx, core, *measured_speed, *measured_fps)
                        .or(shortcut);
                    if let Some(action) = action {
                        session.pending_actions.push(action);
                        ctx.request_repaint_of(egui::ViewportId::ROOT);
                    }
                    if session.core.running && !session.core.cpu.frontend_status().2 {
                        let focused = ctx.input(|i| {
                            i.focused || i.raw.viewports.values().any(|v| v.focused == Some(true))
                        });
                        ctx.request_repaint_after(Duration::from_millis(if focused {
                            50
                        } else {
                            200
                        }));
                    }
                },
            );
        }
        if serial_open {
            let shared = Arc::clone(&self.session);
            ctx.show_viewport_deferred(
                serial_id(),
                egui::ViewportBuilder::default()
                    .with_title("rustedGB — Serial Console")
                    .with_inner_size([680.0, 420.0])
                    .with_min_inner_size([380.0, 240.0]),
                move |ctx, _class| {
                    let mut session = shared.lock().expect("frontend state poisoned");
                    if ctx.input(|i| i.viewport().close_requested()) {
                        session.serial_open = false;
                        ctx.request_repaint_of(egui::ViewportId::ROOT);
                        return;
                    }
                    let Session {
                        serial_console,
                        core,
                        ..
                    } = &mut *session;
                    serial_console.show(ctx, core);
                    if fallback {
                        if let Some(action) = super::menu::execution_shortcut(ctx) {
                            session.pending_actions.push(action);
                            ctx.request_repaint_of(egui::ViewportId::ROOT);
                        }
                    }
                    if session.core.running && !session.core.cpu.frontend_status().2 {
                        ctx.request_repaint_after(Duration::from_millis(100));
                    }
                },
            );
        }
        if input_open {
            let shared = Arc::clone(&self.session);
            ctx.show_viewport_deferred(
                joypad_id(),
                egui::ViewportBuilder::default()
                    .with_title("rustedGB — Joypad")
                    .with_inner_size([430.0, 480.0])
                    .with_min_inner_size([340.0, 360.0]),
                move |ctx, _class| {
                    let mut session = shared.lock().expect("frontend state poisoned");
                    if ctx.input(|i| i.viewport().close_requested()) {
                        session.input_open = false;
                        session.input.remapping = None;
                        session.child_keys = JOYPAD_BUTTONS.map(|b| (b, false));
                        ctx.request_repaint_of(egui::ViewportId::ROOT);
                        return;
                    }
                    let was_remapping = session.input.remapping;
                    let old_bindings = session.input.bindings;
                    session.input.capture_binding(ctx);
                    let keys = session.input.sample(ctx);
                    let changed = keys != session.child_keys;
                    session.child_keys = keys;
                    if ctx.input(|i| i.focused) {
                        for (b, down) in keys {
                            session.input.set_pressed(b, down);
                        }
                    }
                    let Session { input, core, .. } = &mut *session;
                    super::panels::joypad_window(ctx, input, core);
                    if changed
                        || was_remapping != session.input.remapping
                        || old_bindings != session.input.bindings
                    {
                        ctx.request_repaint_of(egui::ViewportId::ROOT);
                    }
                    if fallback {
                        if let Some(action) = super::menu::execution_shortcut(ctx) {
                            session.pending_actions.push(action);
                            ctx.request_repaint_of(egui::ViewportId::ROOT);
                        }
                    }
                },
            );
        }
    }
}
