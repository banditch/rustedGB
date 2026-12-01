use super::{
    controller::{CLOCK_HZ, Controller, SPEEDS, cycle_budget, speed_label},
    menu::Action,
    panels::DebuggerPanels,
    video,
};
use eframe::egui::{self, Color32, TextureHandle, TextureOptions};
use std::time::{Duration, Instant};

pub struct App {
    core: Controller,
    debugger_open: bool,
    panels: DebuggerPanels,
    texture: TextureHandle,
    last_update: Instant,
    cycle_credit: f64,
    sample_start: Instant,
    sample_cycles: u64,
    sample_frames: u64,
    measured_speed: f64,
    measured_fps: f64,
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
        Self {
            core,
            debugger_open: false,
            panels: DebuggerPanels::default(),
            texture,
            last_update: Instant::now(),
            cycle_credit: 0.0,
            sample_start: Instant::now(),
            sample_cycles: 0,
            sample_frames: 0,
            measured_speed: 0.0,
            measured_fps: 0.0,
            #[cfg(target_os = "macos")]
            native_menu,
        }
    }
    fn reset_measurement(&mut self) {
        self.sample_start = Instant::now();
        self.sample_cycles = self.core.cycles;
        self.sample_frames = self.core.frames;
        self.measured_speed = 0.0;
        self.measured_fps = 0.0;
    }
    fn action(&mut self, action: Action, ctx: &egui::Context) {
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
                let speed = self.core.speed;
                self.core = Controller::default();
                self.core.set_speed(speed);
                self.cycle_credit = 0.0;
                self.reset_measurement();
            }
            Action::Run => {
                if !self.core.running {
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
            Action::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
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
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "macos")]
        {
            let events = self
                .native_menu
                .as_ref()
                .map(|m| m.poll())
                .unwrap_or_default();
            for action in events {
                self.action(action, ctx);
            }
        }
        // Opening is idempotent, avoiding duplicate native and egui shortcut events.
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) {
            self.debugger_open = true;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::O))
            && self.fallback_menu()
        {
            self.action(Action::Open, ctx);
        }
        if self.fallback_menu() {
            if let Some(action) = super::menu::execution_shortcut(ctx) {
                self.action(action, ctx);
            }
        }
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_update).as_secs_f64().min(0.05);
        self.last_update = now;
        if self.core.running {
            self.cycle_credit += cycle_budget(elapsed, self.core.speed);
            let budget = self.cycle_credit.max(0.0) as u64;
            self.cycle_credit -= self.core.run_budget(budget) as f64;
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
        if self.fallback_menu() {
            egui::TopBottomPanel::top("fallback_menu").show(ctx, |ui| {
                egui::menu::bar(ui, |ui| {
                    for (title, action) in [
                        ("Open ROM", Action::Open),
                        ("Close", Action::Close),
                        ("Run", Action::Run),
                        ("Pause", Action::Pause),
                        ("Reset", Action::Reset),
                        ("Debugger", Action::Debug),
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
                {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        if self.core.rom.is_none()
                            && !self.core.message.starts_with("ROM load failed")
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
        if self.debugger_open {
            let id = egui::ViewportId::from_hash_of("rustedgb-debugger");
            let mut close = false;
            let mut action = None;
            let fallback_shortcuts = self.fallback_menu();
            ctx.show_viewport_immediate(id, egui::ViewportBuilder::default().with_title("rustedGB — Debugger").with_inner_size([1120.0,800.0]).with_min_inner_size([740.0,520.0]), |ctx, _class| {
                if ctx.input(|i| i.viewport().close_requested()) { close = true; }
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::D)) { /* already open */ }
                let shortcut = if fallback_shortcuts {
                    super::menu::execution_shortcut(ctx)
                } else {
                    None
                };
                action = self.panels.show(ctx, &mut self.core, self.measured_speed, self.measured_fps).or(shortcut);
            });
            if close {
                self.debugger_open = false;
            }
            if let Some(action) = action {
                self.action(action, ctx);
            }
        }
        // Poll native menu events and pace emulation even while the emulator is paused.
        ctx.request_repaint_after(Duration::from_millis(8));
    }
}
