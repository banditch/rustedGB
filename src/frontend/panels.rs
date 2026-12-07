use super::{
    controller::{
        Controller, InputConfig, JOYPAD_BUTTONS, SPEEDS, button_name, button_short_name, key_label,
        speed_label,
    },
    disassembler,
    menu::Action,
    video,
};
use crate::bus::{Bus, joy::Button};
use eframe::egui::{
    self, Color32, ColorImage, Context, RichText, TextureHandle, TextureOptions, Ui,
};
use ux::u2;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Memory,
    Stack,
    Ppu,
    Tiles,
    Background,
    Window,
    Oam,
    Timer,
}

#[derive(Default)]
pub struct DebuggerPanels {
    tab: Tab,
    memory_address: u16,
    memory_input: String,
    breakpoint_input: String,
    disassembly_address: u16,
    disassembly_input: String,
    manual_disassembly: bool,
    texture: Option<TextureHandle>,
    graphics_cache: Option<(Tab, usize, bool, u8, Box<[u8; 8192]>)>,
    tile_selected: usize,
    show_tile_grid: bool,
    graphics_zoom: f32,
    selected_memory: Option<u16>,
    last_disassembly_pc: Option<u16>,
}
fn hex_input(text: &str) -> Option<u16> {
    let t = text.trim();
    let t = t
        .strip_prefix("0x")
        .or_else(|| t.strip_prefix("0X"))
        .or_else(|| t.strip_prefix('$'))
        .unwrap_or(t);
    u16::from_str_radix(t, 16).ok()
}
fn hex_byte(bus: &Bus, address: u16) -> String {
    bus.read_byte(address)
        .map(|v| format!("{v:02X}"))
        .unwrap_or_else(|| "--".into())
}
fn mono(ui: &mut Ui, value: impl Into<String>) {
    ui.label(RichText::new(value.into()).monospace());
}
fn field(ui: &mut Ui, name: &str, value: impl Into<String>) {
    mono(ui, name);
    mono(ui, value);
    ui.end_row();
}

impl DebuggerPanels {
    pub fn show(
        &mut self,
        ctx: &Context,
        core: &mut Controller,
        measured_speed: f64,
        measured_fps: f64,
    ) -> Option<Action> {
        let mut action = None;
        egui::TopBottomPanel::top("debug_toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (title, cmd) in [
                    ("Open ROM…", Action::Open),
                    ("Step · ⌘7", Action::Step),
                    ("Frame · ⌘8", Action::StepFrame),
                    ("Run · ⌘5", Action::Run),
                    ("Pause · ⌘6", Action::Pause),
                    ("Reset · ⌘9", Action::Reset),
                    ("Joypad · ⌘J", Action::Input),
                    ("Serial · ⌘L", Action::Serial),
                ] {
                    if ui.button(title).clicked() {
                        action = Some(cmd);
                    }
                }
                ui.separator();
                ui.colored_label(
                    if core.running && core.cpu.frontend_status().2 {
                        Color32::from_rgb(185, 125, 25)
                    } else if core.running {
                        Color32::from_rgb(35, 145, 76)
                    } else {
                        Color32::from_rgb(190, 55, 50)
                    },
                    if core.running && core.cpu.frontend_status().2 {
                        "● STOPPED"
                    } else if core.running {
                        "● RUNNING"
                    } else {
                        "● PAUSED"
                    },
                );
                if core.message != "Paused" && core.message != "Running" {
                    ui.label(&core.message);
                }
                ui.separator();
                if ui
                    .button(if ctx.style().visuals.dark_mode {
                        "Light theme"
                    } else {
                        "Dark theme"
                    })
                    .clicked()
                {
                    ctx.set_visuals(if ctx.style().visuals.dark_mode {
                        egui::Visuals::light()
                    } else {
                        egui::Visuals::dark()
                    });
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label("Speed");
                // The first detent is 0.01x; all others are quarter-speed steps.
                let mut index = SPEEDS
                    .iter()
                    .position(|&speed| speed == core.speed)
                    .unwrap_or(4);
                ui.spacing_mut().slider_width = (ui.available_width() - 115.0).clamp(80.0, 320.0);
                if ui
                    .add(egui::Slider::new(&mut index, 0..=SPEEDS.len() - 1).show_value(false))
                    .changed()
                {
                    action = Some(Action::Speed(SPEEDS[index]));
                }
                mono(ui, speed_label(SPEEDS[index]));
                ui.separator();
                mono(
                    ui,
                    format!("Actual {:.3}x · {:.2} FPS", measured_speed, measured_fps),
                );
                if ui
                    .button("1x")
                    .on_hover_text("Restore normal speed")
                    .clicked()
                {
                    action = Some(Action::Speed(1.0));
                }
            });
        });
        egui::TopBottomPanel::bottom("debug_status").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                let rom = core
                    .rom
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy())
                    .unwrap_or_else(|| "No ROM".into());
                mono(
                    ui,
                    format!(
                        "{rom} | PC {:04X} | Steps {} | T-cycles {} | Frames {}",
                        core.cpu.frontend_pc(),
                        core.steps,
                        core.cycles,
                        core.frames
                    ),
                );
            });
        });
        egui::TopBottomPanel::top("debug_upper")
            .resizable(true)
            .default_height(290.0)
            .min_height(190.0)
            .show(ctx, |ui| {
                // Keep the disassembly wide; use the other half for separate CPU and breakpoint panels.
                ui.columns(2, |cols| {
                    self.disassembly(&mut cols[0], core);
                    let right = &mut cols[1];
                    egui::ScrollArea::vertical()
                        .id_salt("processor_scroll")
                        .show(right, |ui| {
                            if ui.available_width() >= 540.0 {
                                ui.columns(2, |cols| {
                                    self.processor(&mut cols[0], core);
                                    self.breakpoints(&mut cols[1], core);
                                });
                            } else {
                                self.processor(ui, core);
                                ui.separator();
                                self.breakpoints(ui, core);
                            }
                        });
                });
            });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (tab, label) in [
                    (Tab::Memory, "Memory"),
                    (Tab::Stack, "Stack"),
                    (Tab::Ppu, "PPU"),
                    (Tab::Tiles, "Tiles"),
                    (Tab::Background, "BG Map"),
                    (Tab::Window, "Window Map"),
                    (Tab::Oam, "OAM"),
                    (Tab::Timer, "Timer / IRQ"),
                ] {
                    ui.selectable_value(&mut self.tab, tab, label);
                }
            });
            ui.separator();
            match self.tab {
                Tab::Memory => self.memory(ui, core),
                Tab::Stack => self.stack(ui, core),
                Tab::Ppu => self.ppu(ui, core),
                Tab::Tiles | Tab::Background | Tab::Window => self.graphics(ui, core),
                Tab::Oam => self.oam(ui, core),
                Tab::Timer => self.timer(ui, core),
            }
        });
        action
    }
    fn disassembly(&mut self, ui: &mut Ui, core: &mut Controller) {
        ui.heading(RichText::new("DISASSEMBLY").monospace());
        ui.horizontal(|ui| {
            if ui.button("Follow PC").clicked() {
                self.manual_disassembly = false;
                self.last_disassembly_pc = None;
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.disassembly_input)
                    .desired_width(65.0)
                    .hint_text("ADDR"),
            );
            if ui.button("Go").clicked() {
                if let Some(addr) = hex_input(&self.disassembly_input) {
                    self.disassembly_address = addr;
                    self.manual_disassembly = true;
                }
            }
        });
        let pc = core.cpu.frontend_pc();
        let mut addr = if self.manual_disassembly {
            self.disassembly_address
        } else {
            pc
        };
        let follow_changed = !self.manual_disassembly && self.last_disassembly_pc != Some(pc);
        self.last_disassembly_pc = Some(pc);
        let mut scroll = egui::ScrollArea::vertical().id_salt("disassembly_scroll");
        if follow_changed {
            scroll = scroll.vertical_scroll_offset(0.0);
        }
        scroll.show(ui, |ui| {
            let width = ui.available_width().max(1.0);
            let font = egui::FontId::monospace(12.0);
            let accent = if ui.visuals().dark_mode {
                Color32::from_rgb(96, 220, 155)
            } else {
                Color32::from_rgb(15, 112, 78)
            };
            let (header_rect, _) =
                ui.allocate_exact_size(egui::vec2(width, 20.0), egui::Sense::hover());
            let header = header_rect.center().y;
            let left = header_rect.left();
            for (x, label) in [
                (7., "BP"),
                (42., "ADDR"),
                (100., "BYTES"),
                (180., "INSTRUCTION"),
            ] {
                ui.painter().text(
                    egui::pos2(left + x, header),
                    egui::Align2::LEFT_CENTER,
                    label,
                    font.clone(),
                    ui.visuals().widgets.noninteractive.fg_stroke.color,
                );
            }
            for row in 0..96 {
                let bus = core.cpu.frontend_bus();
                let op = bus.read_byte(addr);
                let b = bus.read_byte(addr.wrapping_add(1));
                let c = bus.read_byte(addr.wrapping_add(2));
                let (len, mut text) = op
                    .map(|op| disassembler::decode(op, b.unwrap_or(0), c.unwrap_or(0), addr))
                    .unwrap_or((1, "-- unmapped --".into()));
                if (len >= 2 && b.is_none()) || (len >= 3 && c.is_none()) {
                    text = "<unmapped operand>".into();
                }
                let bytes = (0..len)
                    .map(|i| hex_byte(bus, addr.wrapping_add(i)))
                    .collect::<Vec<_>>()
                    .join(" ");
                let current = core.rom.is_some() && addr == pc;
                let has = core.breakpoints.contains(&addr);
                let (r, response) =
                    ui.allocate_exact_size(egui::vec2(width, 19.0), egui::Sense::click());
                let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
                if current {
                    painter.rect_filled(r, 3.0, Color32::from_rgba_unmultiplied(38, 155, 110, 35));
                    painter.rect_filled(
                        egui::Rect::from_min_size(r.min, egui::vec2(3.0, r.height())),
                        1.0,
                        accent,
                    );
                } else if response.hovered() || row % 2 == 0 {
                    painter.rect_filled(r, 2.0, ui.visuals().faint_bg_color);
                }
                let dot = egui::pos2(r.left() + 16.0, r.center().y);
                if has {
                    painter.circle_filled(dot, 5.0, Color32::from_rgb(207, 70, 70));
                } else {
                    painter.circle_stroke(
                        dot,
                        3.0,
                        egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.fg_stroke.color),
                    );
                }
                let fg = ui.visuals().text_color();
                for (x, label) in [(42., format!("{addr:04X}")), (100., bytes), (180., text)] {
                    painter.text(
                        egui::pos2(r.left() + x, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        label,
                        font.clone(),
                        if current { accent } else { fg },
                    );
                }
                if response.clicked() {
                    if has {
                        core.breakpoints.remove(&addr);
                    } else {
                        core.breakpoints.insert(addr);
                    }
                }
                response.on_hover_text("Click row to toggle breakpoint");
                addr = addr.wrapping_add(len);
            }
        });
    }
    fn processor(&self, ui: &mut Ui, core: &Controller) {
        ui.heading(RichText::new("PROCESSOR — SM83").monospace());
        let [af, bc, de, hl] = core.cpu.frontend_pairs();
        let (ime, halt, stop) = core.cpu.frontend_status();
        egui::Grid::new("cpu_regs").striped(true).show(ui, |ui| {
            for (name, value) in [
                ("AF", af),
                ("BC", bc),
                ("DE", de),
                ("HL", hl),
                ("SP", core.cpu.frontend_sp()),
                ("PC", core.cpu.frontend_pc()),
            ] {
                field(ui, name, format!("{value:04X}"));
            }
            field(
                ui,
                "Flags",
                format!(
                    "Z:{} N:{} H:{} C:{}",
                    (af >> 7) & 1,
                    (af >> 6) & 1,
                    (af >> 5) & 1,
                    (af >> 4) & 1
                ),
            );
            field(
                ui,
                "IME / HALT / STOP",
                format!("{} / {} / {}", ime as u8, halt as u8, stop as u8),
            );
        });
    }
    fn breakpoints(&mut self, ui: &mut Ui, core: &mut Controller) {
        ui.heading(RichText::new("BREAKPOINTS").monospace());
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.breakpoint_input)
                    .desired_width(80.0)
                    .hint_text("0150"),
            );
            if ui.button("Add").clicked() {
                if let Some(addr) = hex_input(&self.breakpoint_input) {
                    core.breakpoints.insert(addr);
                }
            }
            if ui.button("Clear").clicked() {
                core.breakpoints.clear();
            }
        });
        if core.breakpoints.is_empty() {
            ui.weak("No breakpoints");
        }
        let mut remove = None;
        for addr in &core.breakpoints {
            ui.horizontal(|ui| {
                mono(ui, format!("${addr:04X}"));
                if ui.small_button("Remove").clicked() {
                    remove = Some(*addr);
                }
            });
        }
        if let Some(addr) = remove {
            core.breakpoints.remove(&addr);
        }
    }
    fn memory(&mut self, ui: &mut Ui, core: &Controller) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("◀").clicked() {
                self.memory_address = self.memory_address.saturating_sub(256);
            }
            if ui.button("▶").clicked() {
                self.memory_address = self.memory_address.saturating_add(256).min(0xFF00);
            }
            if ui.button("PC").clicked() {
                self.memory_address = core.cpu.frontend_pc() & 0xFFF0;
                self.selected_memory = Some(core.cpu.frontend_pc());
            }
            if ui.button("SP").clicked() {
                self.memory_address = core.cpu.frontend_sp() & 0xFFF0;
                self.selected_memory = Some(core.cpu.frontend_sp());
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.memory_input)
                    .desired_width(70.0)
                    .hint_text("C000"),
            );
            if ui.button("Go").clicked() {
                if let Some(a) = hex_input(&self.memory_input) {
                    self.memory_address = a & 0xFFF0;
                    self.selected_memory = Some(a);
                }
            }
            for (name, a) in [
                ("ROM", 0x0000),
                ("VRAM", 0x8000),
                ("WRAM", 0xC000),
                ("OAM", 0xFE00),
                ("I/O", 0xFF00),
            ] {
                if ui.small_button(name).clicked() {
                    self.memory_address = a;
                    self.selected_memory = Some(a);
                }
            }
        });
        ui.weak("Click any byte · Blue: PC · Green: SP · Purple: both · Outline: selected");
        let bus = core.cpu.frontend_bus();
        let start = self.memory_address.min(0xFF00);
        let pc = core.cpu.frontend_pc();
        let sp = core.cpu.frontend_sp();
        let selected = self.selected_memory.or(Some(pc));
        if let Some(addr) = selected {
            let value = bus.read_byte(addr);
            let ascii = value
                .filter(|b| (32..=126).contains(b))
                .map(char::from)
                .unwrap_or('.');
            ui.horizontal_wrapped(|ui| {
                mono(ui, format!("Selected ${addr:04X}"));
                mono(
                    ui,
                    format!(
                        "HEX {}",
                        value
                            .map(|v| format!("{v:02X}"))
                            .unwrap_or_else(|| "--".into())
                    ),
                );
                mono(
                    ui,
                    format!(
                        "DEC {}",
                        value.map(|v| v.to_string()).unwrap_or_else(|| "--".into())
                    ),
                );
                mono(ui, format!("ASCII {ascii}"));
                if addr == pc {
                    ui.colored_label(Color32::from_rgb(70, 140, 220), "PC");
                }
                if addr == sp {
                    ui.colored_label(Color32::from_rgb(70, 165, 105), "SP");
                }
            });
        }
        let cell_width = ((ui.available_width() - 230.0) / 16.0 - 6.0).clamp(23.0, 55.0);
        egui::ScrollArea::both()
            .id_salt("memory_scroll")
            .show(ui, |ui| {
                egui::Grid::new("memory_grid")
                    .striped(true)
                    .spacing([6.0, 4.0])
                    .show(ui, |ui| {
                        ui.strong("ADDR");
                        for i in 0..16 {
                            mono(ui, format!("{i:02X}"));
                        }
                        ui.strong("ASCII");
                        ui.end_row();
                        for row in 0..16u16 {
                            let base = start + row * 16;
                            ui.horizontal(|ui| {
                                mono(ui, format!("{base:04X}"));
                                if pc & 0xFFF0 == base {
                                    ui.label(RichText::new("PC").small());
                                }
                                if sp & 0xFFF0 == base {
                                    ui.label(RichText::new("SP").small());
                                }
                            });
                            let mut ascii = String::new();
                            for i in 0..16 {
                                let a = base + i;
                                let value = bus.read_byte(a);
                                let label = hex_byte(bus, a);
                                let is_selected = selected == Some(a);
                                let is_pc = a == pc;
                                let is_sp = a == sp;
                                let mut fill = Color32::TRANSPARENT;
                                if is_pc {
                                    fill = Color32::from_rgb(185, 215, 255);
                                }
                                if is_sp {
                                    fill = Color32::from_rgb(205, 235, 205);
                                }
                                if is_pc && is_sp {
                                    fill = Color32::from_rgb(211, 199, 245);
                                }
                                let mut label = RichText::new(label).monospace();
                                if is_pc || is_sp {
                                    label = label.color(Color32::from_rgb(25, 38, 50)).strong();
                                }
                                let button = egui::Button::new(label)
                                    .stroke(if is_selected {
                                        egui::Stroke::new(1.5, ui.visuals().selection.stroke.color)
                                    } else {
                                        egui::Stroke::NONE
                                    })
                                    .fill(fill)
                                    .frame(true)
                                    .min_size(egui::vec2(cell_width, 18.0));
                                if ui.add(button).clicked() {
                                    self.selected_memory = Some(a);
                                }
                                ascii.push(
                                    value
                                        .filter(|b| (32..=126).contains(b))
                                        .map(char::from)
                                        .unwrap_or('.'),
                                );
                            }
                            mono(ui, ascii);
                            ui.end_row();
                        }
                    });
            });
    }
    fn stack(&self, ui: &mut Ui, core: &Controller) {
        let sp = core.cpu.frontend_sp();
        let bus = core.cpu.frontend_bus();
        ui.horizontal_wrapped(|ui| {
            ui.heading("STACK");
            mono(ui, format!("SP ${sp:04X}"));
            ui.weak("Raw memory near SP · not a reconstructed call stack");
        });
        ui.separator();
        egui::ScrollArea::vertical().show(ui, |ui| {
            // Include the area below SP for inspecting previous stack writes.
            // Do not wrap past either end of the address space.
            let start = sp.saturating_sub(32);
            let end = (sp as u32 + 96).min(0x10000);
            let count = ((end - start as u32) / 2) as usize;
            let columns = ((ui.available_width() / 175.0) as usize).clamp(1, 4);
            ui.columns(columns, |cols| {
                let rows = count.div_ceil(columns).max(1);
                for (col, ui) in cols.iter_mut().enumerate() {
                    egui::Grid::new(("stack_grid", col)).striped(true).spacing([12.0, 5.0]).show(ui, |ui| {
                        ui.strong("ADDR"); ui.strong("WORD"); ui.strong("SP ±"); ui.end_row();
                        for i in col*rows..((col+1)*rows).min(count) {
                            let a = start + (i*2) as u16;
                            let word = match (bus.read_byte(a), bus.read_byte(a+1)) {
                                (Some(lo), Some(hi)) => format!("{:04X}", u16::from_le_bytes([lo,hi])),
                                _ => "----".into(),
                            };
                            let delta = a as i32 - sp as i32;
                            if a == sp {
                                let accent = Color32::from_rgb(35,145,90);
                                ui.label(RichText::new(format!("{a:04X}")).monospace().strong().color(accent));
                                ui.label(RichText::new(word).monospace().strong().color(accent));
                                ui.label(RichText::new("SP").monospace().strong().color(accent));
                            } else {
                                mono(ui, format!("{a:04X}")); mono(ui, word); mono(ui, format!("{delta:+}"));
                            }
                            ui.end_row();
                        }
                    });
                }
            });
            ui.separator();
            ui.weak("Negative offsets are below SP, not active stack entries. Address $FFFF is IE, not RAM.");
        });
    }
    fn ppu(&self, ui: &mut Ui, core: &Controller) {
        let p = &core.cpu.frontend_bus().ppu;
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("ppu_regs").striped(true).show(ui, |ui| {
                for (name, value) in [
                    ("lcdc.0", p.lcdc.0),
                    ("STAT", p.stat),
                    ("LY", p.ly),
                    ("LYC", p.lyc),
                    ("SCX", p.scx),
                    ("SCY", p.scy),
                    ("WX", p.wx),
                    ("WY", p.wy),
                    ("BGP", p.bgp),
                    ("OBP0", p.obp0),
                    ("OBP1", p.obp1),
                ] {
                    field(ui, name, format!("${value:02X} ({value})"));
                }
                field(ui, "Mode", format!("{}", p.stat & 3));
                field(ui, "Line T-cycle", p.t.to_string());
                field(ui, "STAT IRQ line", p.stat_irq.to_string());
            });
        });
    }
    fn timer(&self, ui: &mut Ui, core: &Controller) {
        let b = core.cpu.frontend_bus();
        egui::Grid::new("timer_regs").striped(true).show(ui, |ui| {
            for (name, addr) in [
                ("DIV", 0xFF04),
                ("TIMA", 0xFF05),
                ("TMA", 0xFF06),
                ("TAC", 0xFF07),
                ("IF", 0xFF0F),
                ("IE", 0xFFFF),
            ] {
                field(ui, name, hex_byte(b, addr));
            }
            field(ui, "Internal DIV", format!("{:04X}", b.timer.div));
            field(ui, "DMA active", b.dma.is_active().to_string());
        });
    }
    fn graphics(&mut self, ui: &mut Ui, core: &Controller) {
        let p = &core.cpu.frontend_bus().ppu;
        let tiles = self.tab == Tab::Tiles;
        let background = self.tab == Tab::Background;
        let map = if p.lcdc.0 & (if background { 0x08 } else { 0x40 }) == 0 {
            0x1800
        } else {
            0x1C00
        };
        let unsigned = p.lcdc.0 & 0x10 != 0;
        ui.horizontal_wrapped(|ui| {
            if tiles {
                mono(ui, "384 tiles · 16 × 24 · $8000–$97FF");
            } else {
                mono(
                    ui,
                    format!(
                        "Map ${:04X} · 256 × 256 · {}",
                        map + 0x8000,
                        if unsigned {
                            "$8000 unsigned"
                        } else {
                            "$9000 signed"
                        }
                    ),
                );
            }
            ui.checkbox(&mut self.show_tile_grid, "Grid");
            ui.label("Zoom");
            ui.add(egui::Slider::new(&mut self.graphics_zoom, 0.0..=4.0).step_by(1.0));
            if self.graphics_zoom == 0.0 {
                ui.weak("Fit");
            }
        });
        let stale =
            self.graphics_cache
                .as_ref()
                .is_none_or(|(tab, address, mode, palette, vram)| {
                    *tab != self.tab
                        || (!tiles && (*address != map || *mode != unsigned || *palette != p.bgp))
                        || vram.as_ref() != &p.vram
                });
        if stale || self.texture.is_none() {
            let image = if tiles {
                tile_image(&p.vram)
            } else {
                map_image(&p.vram, map, unsigned, p.bgp)
            };
            if let Some(tex) = self.texture.as_mut() {
                tex.set(image, TextureOptions::NEAREST);
            } else {
                self.texture = Some(ui.ctx().load_texture(
                    "debug_vram",
                    image,
                    TextureOptions::NEAREST,
                ));
            }
            self.graphics_cache = Some((self.tab, map, unsigned, p.bgp, Box::new(p.vram)));
        }
        let dims = if tiles {
            egui::vec2(128.0, 192.0)
        } else {
            egui::vec2(256.0, 256.0)
        };
        let Some(tex) = &self.texture else {
            return;
        };
        let available = ui.available_size();
        let scale = if self.graphics_zoom == 0.0 {
            (((available.x * 0.5 - 16.0) / dims.x).min((available.y - 12.0) / dims.y)).max(0.1)
        } else {
            self.graphics_zoom
        };
        ui.columns(2, |cols| {
            egui::ScrollArea::both()
                .id_salt("graphics_view")
                .show(&mut cols[0], |ui| {
                    // Use the exact painted image bounds, not the widget's possibly expanded response rect.
                    let (rect, response) =
                        ui.allocate_exact_size(dims * scale, egui::Sense::click());
                    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
                    painter.image(
                        tex.id(),
                        rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                    let stroke = egui::Stroke::new(0.5, Color32::from_black_alpha(100));
                    if self.show_tile_grid {
                        for x in (8..dims.x as usize).step_by(8) {
                            let px = rect.left() + x as f32 * scale;
                            painter.line_segment(
                                [egui::pos2(px, rect.top()), egui::pos2(px, rect.bottom())],
                                stroke,
                            );
                        }
                        for y in (8..dims.y as usize).step_by(8) {
                            let py = rect.top() + y as f32 * scale;
                            painter.line_segment(
                                [egui::pos2(rect.left(), py), egui::pos2(rect.right(), py)],
                                stroke,
                            );
                        }
                    }
                    if tiles {
                        if let Some(pos) = response.interact_pointer_pos() {
                            if response.clicked() {
                                let x = ((pos.x - rect.left()) / (8.0 * scale)) as usize;
                                let y = ((pos.y - rect.top()) / (8.0 * scale)) as usize;
                                self.tile_selected = (y.min(23) * 16 + x.min(15)).min(383);
                            }
                        }
                        let pos = rect.min
                            + egui::vec2(
                                (self.tile_selected % 16 * 8) as f32,
                                (self.tile_selected / 16 * 8) as f32,
                            ) * scale;
                        painter.rect_stroke(
                            egui::Rect::from_min_size(pos, egui::vec2(8.0, 8.0) * scale),
                            0.0,
                            egui::Stroke::new(1.5, Color32::WHITE),
                            egui::StrokeKind::Inside,
                        );
                    } else if background {
                        for (x, w) in wrapped_span(p.scx as usize, 160) {
                            for (y, h) in wrapped_span(p.scy as usize, 144) {
                                if w == 0 || h == 0 {
                                    continue;
                                }
                                let r = egui::Rect::from_min_size(
                                    rect.min + egui::vec2(x as f32, y as f32) * scale,
                                    egui::vec2(w as f32, h as f32) * scale,
                                );
                                painter.rect_stroke(
                                    r,
                                    0.0,
                                    egui::Stroke::new(1.5, Color32::WHITE),
                                    egui::StrokeKind::Inside,
                                );
                            }
                        }
                    }
                });
            let ui = &mut cols[1];
            if tiles {
                ui.heading(RichText::new("TILE INSPECTOR").monospace());
                ui.add(egui::Slider::new(&mut self.tile_selected, 0..=383).text("Tile"));
                mono(
                    ui,
                    format!("VRAM ${:04X}", 0x8000 + self.tile_selected * 16),
                );
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(128.0, 128.0), egui::Sense::hover());
                for y in 0..8 {
                    for x in 0..8 {
                        let col =
                            video::color(video::tile_pixel(&p.vram, self.tile_selected * 16, x, y));
                        ui.painter().rect_filled(
                            egui::Rect::from_min_size(
                                rect.min + egui::vec2(x as f32 * 16.0, y as f32 * 16.0),
                                egui::vec2(16.0, 16.0),
                            ),
                            0.0,
                            col,
                        );
                    }
                }
                for y in 0..8 {
                    let off = self.tile_selected * 16 + y * 2;
                    mono(
                        ui,
                        format!("{y}: {:02X} {:02X}", p.vram[off], p.vram[off + 1]),
                    );
                }
            } else {
                ui.heading(
                    RichText::new(if background { "BACKGROUND" } else { "WINDOW" }).monospace(),
                );
                let enabled = p.lcdc.0 & 1 != 0 && (background || p.lcdc.0 & 0x20 != 0);
                mono(ui, if enabled { "Enabled" } else { "Disabled" });
                mono(ui, format!("BGP ${:02X}", p.bgp));
                if background {
                    mono(ui, format!("SCX {}   SCY {}", p.scx, p.scy));
                    ui.label("White outline: 160 × 144 viewport (wraps at map edges).");
                } else {
                    mono(ui, format!("WX {}   WY {}", p.wx, p.wy));
                    mono(ui, format!("Screen origin ({}, {})", p.wx as i16 - 7, p.wy));
                }
                ui.weak("Map data is visible even when the layer is disabled.");
            }
        });
    }
    fn oam(&mut self, ui: &mut Ui, core: &Controller) {
        let p = &core.cpu.frontend_bus().ppu;
        let height = if p.lcdc.0 & 4 != 0 { 16 } else { 8 };
        egui::ScrollArea::both().show(ui, |ui| {
            egui::Grid::new("oam_grid").striped(true).show(ui, |ui| {
                for h in [
                    "OBJ", "Y", "X", "Tile", "Flags", "Palette", "Priority", "Preview",
                ] {
                    ui.strong(h);
                }
                ui.end_row();
                for (i, o) in p.oam.chunks_exact(4).enumerate() {
                    mono(ui, format!("{i:02}"));
                    mono(ui, format!("{}", o[0] as i16 - 16));
                    mono(ui, format!("{}", o[1] as i16 - 8));
                    mono(ui, format!("{:02X}", o[2]));
                    mono(ui, format!("{:02X}", o[3]));
                    mono(ui, if o[3] & 0x10 != 0 { "OBP1" } else { "OBP0" });
                    mono(
                        ui,
                        if o[3] & 0x80 != 0 {
                            "Behind BG"
                        } else {
                            "Front"
                        },
                    );
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(16.0, height as f32 * 2.0),
                        egui::Sense::hover(),
                    );
                    let palette = if o[3] & 0x10 != 0 { p.obp1 } else { p.obp0 };
                    let base = if height == 16 { o[2] & 0xFE } else { o[2] };
                    for y in 0..height {
                        for x in 0..8 {
                            let sy = if o[3] & 0x40 != 0 { height - 1 - y } else { y };
                            let sx = if o[3] & 0x20 != 0 { 7 - x } else { x };
                            let idx = video::tile_pixel(
                                &p.vram,
                                base as usize * 16 + sy / 8 * 16,
                                sx,
                                sy % 8,
                            );
                            let col = if u8::from(idx) == 0 {
                                if (x + y) % 2 == 0 {
                                    Color32::GRAY
                                } else {
                                    Color32::LIGHT_GRAY
                                }
                            } else {
                                video::color(palette_shade(palette, idx))
                            };
                            let pos = rect.min + egui::vec2(x as f32 * 2.0, y as f32 * 2.0);
                            ui.painter().rect_filled(
                                egui::Rect::from_min_size(pos, egui::vec2(2.0, 2.0)),
                                0.0,
                                col,
                            );
                        }
                    }
                    ui.end_row();
                }
            });
        });
    }
}

pub fn joypad_window(ctx: &Context, input: &mut InputConfig, core: &Controller) {
    egui::CentralPanel::default().show(ctx, |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("JOYPAD");
                if ui.button("Reset keys").clicked() {
                    input.reset_defaults();
                }
            });
            ui.weak("Play in this window or the game window. Click a key to rebind.");
            let width = ui.available_width().max(1.0);
            let scale = (width / 400.0).min(1.4);
            let size = egui::vec2(width, 188.0 * scale);
            let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
            let painter = ui.painter().with_clip_rect(r.intersect(ui.clip_rect()));
            let origin = r.center() - egui::vec2(200.0, 94.0) * scale;
            let pos = |x: f32, y: f32| origin + egui::vec2(x, y) * scale;
            painter.rect_filled(r.shrink(2.0), 16.0, Color32::from_rgb(35, 40, 48));
            for (button, x, y, w, h) in [
                (Button::Up, 76., 24., 42., 42.),
                (Button::Left, 34., 66., 42., 42.),
                (Button::Right, 118., 66., 42., 42.),
                (Button::Down, 76., 108., 42., 42.),
                (Button::B, 232., 77., 50., 50.),
                (Button::A, 304., 47., 50., 50.),
                (Button::Select, 193., 145., 72., 22.),
                (Button::Start, 282., 145., 72., 22.),
            ] {
                let rect = egui::Rect::from_min_size(pos(x, y), egui::vec2(w, h) * scale);
                let down = input.is_pressed(button);
                let base = match button {
                    Button::A | Button::B => Color32::from_rgb(111, 45, 77),
                    _ => Color32::from_rgb(69, 78, 91),
                };
                let fill = if down {
                    Color32::from_rgb(92, 230, 151)
                } else {
                    base
                };
                let radius = if matches!(button, Button::A | Button::B) {
                    25.0
                } else {
                    6.0
                };
                if down {
                    painter.rect_filled(
                        rect.expand(3.0),
                        radius,
                        Color32::from_rgba_unmultiplied(92, 230, 151, 70),
                    );
                }
                painter.rect_filled(rect, radius, fill);
                painter.text(
                    rect.center(),
                    egui::Align2::CENTER_CENTER,
                    button_short_name(button),
                    egui::FontId::monospace(14.0 * scale),
                    if down { Color32::BLACK } else { Color32::WHITE },
                );
            }
            painter.rect_filled(
                egui::Rect::from_min_size(pos(76., 66.), egui::vec2(42., 42.) * scale),
                4.0,
                Color32::from_rgb(55, 63, 75),
            );
            ui.horizontal_wrapped(|ui| {
                mono(
                    ui,
                    format!("P1 $FF00: {}", hex_byte(core.cpu.frontend_bus(), 0xFF00)),
                );
                mono(
                    ui,
                    format!("IF: {}", hex_byte(core.cpu.frontend_bus(), 0xFF0F)),
                );
                mono(
                    ui,
                    format!(
                        "{} pressed",
                        JOYPAD_BUTTONS
                            .iter()
                            .filter(|&&b| input.is_pressed(b))
                            .count()
                    ),
                );
            });
            ui.separator();
            ui.heading("Keyboard mapping");
            if let Some(b) = input.remapping {
                ui.label(format!("Press a key for {} — Esc cancels", button_name(b)));
            } else {
                ui.weak("Click a binding to change it. Duplicate keys swap assignments.");
            }
            let pairs = if ui.available_width() >= 310.0 { 2 } else { 1 };
            let key_width = if pairs == 2 {
                ((ui.available_width() - 150.0) / 2.0).clamp(58.0, 100.0)
            } else {
                100.0
            };
            egui::Grid::new("joypad_keys")
                .num_columns(pairs * 2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    for pair in JOYPAD_BUTTONS.chunks(pairs) {
                        for &b in pair {
                            let label = RichText::new(button_name(b)).strong().color(
                                if input.is_pressed(b) {
                                    Color32::from_rgb(35, 170, 95)
                                } else {
                                    ui.visuals().text_color()
                                },
                            );
                            ui.label(label);
                            let title = if input.remapping == Some(b) {
                                "Press key…".into()
                            } else {
                                key_label(input.key_for(b))
                            };
                            if ui
                                .add_sized([key_width, 24.0], egui::Button::new(title))
                                .clicked()
                            {
                                input.remapping = Some(b);
                            }
                        }
                        ui.end_row();
                    }
                });
        });
    });
}

// Split a viewport span at the circular 256-pixel map boundary.
fn wrapped_span(start: usize, length: usize) -> [(usize, usize); 2] {
    let first = length.min(256 - start);
    [(start, first), (0, length - first)]
}
fn palette_shade(palette: u8, index: u2) -> u2 {
    u2::new((palette >> (u8::from(index) * 2)) & 3)
}
fn tile_image(vram: &[u8]) -> ColorImage {
    let mut image = ColorImage::new([128, 192], Color32::BLACK);
    for t in 0..384 {
        for y in 0..8 {
            for x in 0..8 {
                let px = t % 16 * 8 + x;
                let py = t / 16 * 8 + y;
                image.pixels[py * 128 + px] = video::color(video::tile_pixel(vram, t * 16, x, y));
            }
        }
    }
    image
}
fn map_image(vram: &[u8], map: usize, unsigned: bool, palette: u8) -> ColorImage {
    let mut image = ColorImage::new([256, 256], Color32::BLACK);
    for y in 0..256 {
        for x in 0..256 {
            let id = vram[map + y / 8 * 32 + x / 8];
            let off = if unsigned {
                id as usize * 16
            } else {
                (0x1000i32 + id as i8 as i32 * 16) as usize
            };
            let pixel = video::tile_pixel(vram, off, x % 8, y % 8);
            image.pixels[y * 256 + x] = video::color(palette_shade(palette, pixel));
        }
    }
    image
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn map_viewport_wrap() {
        assert_eq!(wrapped_span(0, 160), [(0, 160), (0, 0)]);
        assert_eq!(wrapped_span(250, 160), [(250, 6), (0, 154)]);
        assert_eq!(wrapped_span(112, 144), [(112, 144), (0, 0)]);
    }
    #[test]
    fn parse_hex() {
        assert_eq!(hex_input("0xFFFF"), Some(65535));
        assert_eq!(hex_input("$0150"), Some(0x150));
        assert_eq!(hex_input("10000"), None);
    }
    #[test]
    fn map_signed_tile() {
        let mut vram = [0; 8192];
        vram[0x1800] = 0xFF;
        vram[0xFF0] = 0x80;
        let image = map_image(&vram, 0x1800, false, 0xE4);
        assert_eq!(image.pixels[0], video::color(u2::new(1)));
    }
}
