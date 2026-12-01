use super::{controller::Controller, disassembler, menu::Action, video};
use crate::bus::Bus;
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
    ui.label(name);
    mono(ui, value);
    ui.end_row();
}

impl DebuggerPanels {
    pub fn show(&mut self, ctx: &Context, core: &mut Controller) -> Option<Action> {
        let mut action = None;
        egui::TopBottomPanel::top("debug_toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (title, cmd) in [
                    ("Open ROM…", Action::Open),
                    ("Step", Action::Step),
                    ("Step Frame", Action::StepFrame),
                    ("Run", Action::Run),
                    ("Pause", Action::Pause),
                    ("Reset", Action::Reset),
                ] {
                    if ui.button(title).clicked() {
                        action = Some(cmd);
                    }
                }
                ui.separator();
                ui.colored_label(
                    if core.running {
                        Color32::from_rgb(35, 145, 76)
                    } else {
                        Color32::from_rgb(190, 55, 50)
                    },
                    if core.running {
                        "● RUNNING"
                    } else {
                        "● PAUSED"
                    },
                );
                ui.label(&core.message);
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
            .default_height(330.0)
            .min_height(190.0)
            .show(ctx, |ui| {
                ui.columns(2, |cols| {
                    self.disassembly(&mut cols[0], core);
                    egui::ScrollArea::vertical()
                        .id_salt("processor_scroll")
                        .show(&mut cols[1], |ui| {
                            self.processor(ui, core);
                            ui.separator();
                            self.breakpoints(ui, core);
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
        ui.heading("DISASSEMBLY");
        ui.horizontal(|ui| {
            if ui.button("Follow PC").clicked() {
                self.manual_disassembly = false;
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
        egui::ScrollArea::vertical()
            .id_salt("disassembly_scroll")
            .show(ui, |ui| {
                egui::Grid::new("disassembly_grid")
                    .striped(true)
                    .spacing([10.0, 3.0])
                    .show(ui, |ui| {
                        for name in ["BP", "ADDR", "BYTES", "INSTRUCTION"] {
                            ui.strong(name);
                        }
                        ui.end_row();
                        for _ in 0..96 {
                            let bus = core.cpu.frontend_bus();
                            let op = bus.read_byte(addr);
                            let b = bus.read_byte(addr.wrapping_add(1));
                            let c = bus.read_byte(addr.wrapping_add(2));
                            let (len, mut text) = op
                                .map(|op| {
                                    disassembler::decode(op, b.unwrap_or(0), c.unwrap_or(0), addr)
                                })
                                .unwrap_or((1, "-- unmapped --".into()));
                            if (len >= 2 && b.is_none()) || (len >= 3 && c.is_none()) {
                                text = "<unmapped operand>".into();
                            }
                            let bytes = (0..len)
                                .map(|i| hex_byte(bus, addr.wrapping_add(i)))
                                .collect::<Vec<_>>()
                                .join(" ");
                            let has = core.breakpoints.contains(&addr);
                            if ui.small_button(if has { "●" } else { "·" }).clicked() {
                                if has {
                                    core.breakpoints.remove(&addr);
                                } else {
                                    core.breakpoints.insert(addr);
                                }
                            }
                            ui.label(
                                RichText::new(format!("{addr:04X}"))
                                    .monospace()
                                    .strong()
                                    .color(if addr == pc {
                                        ui.visuals().selection.stroke.color
                                    } else {
                                        ui.visuals().text_color()
                                    }),
                            );
                            mono(ui, bytes);
                            ui.label(RichText::new(text).monospace().strong().color(
                                if addr == pc {
                                    ui.visuals().selection.stroke.color
                                } else {
                                    ui.visuals().text_color()
                                },
                            ));
                            ui.end_row();
                            addr = addr.wrapping_add(len);
                        }
                    });
            });
    }
    fn processor(&self, ui: &mut Ui, core: &Controller) {
        ui.heading("PROCESSOR — SM83");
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
        ui.heading("BREAKPOINTS");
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
            }
            if ui.button("SP").clicked() {
                self.memory_address = core.cpu.frontend_sp() & 0xFFF0;
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.memory_input)
                    .desired_width(70.0)
                    .hint_text("C000"),
            );
            if ui.button("Go").clicked() {
                if let Some(a) = hex_input(&self.memory_input) {
                    self.memory_address = a & 0xFFF0;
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
                }
            }
        });
        ui.weak("Read-only bus view; -- means unmapped. No CPU timing or access restrictions.");
        let bus = core.cpu.frontend_bus();
        let start = self.memory_address.min(0xFF00);
        egui::ScrollArea::both()
            .id_salt("memory_scroll")
            .show(ui, |ui| {
                egui::Grid::new("memory_grid")
                    .striped(true)
                    .spacing([8.0, 4.0])
                    .show(ui, |ui| {
                        ui.strong("ADDR");
                        for i in 0..16 {
                            mono(ui, format!("{i:02X}"));
                        }
                        ui.strong("ASCII");
                        ui.end_row();
                        for row in 0..16u16 {
                            let base = start + row * 16;
                            mono(ui, format!("{base:04X}"));
                            let mut ascii = String::new();
                            for i in 0..16 {
                                let a = base + i;
                                let value = bus.read_byte(a);
                                let label = hex_byte(bus, a);
                                if a == core.cpu.frontend_pc() {
                                    ui.label(
                                        RichText::new(label)
                                            .monospace()
                                            .background_color(ui.visuals().selection.bg_fill),
                                    );
                                } else {
                                    mono(ui, label);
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
        ui.weak("Words from SP (little endian); not a reconstructed call stack.");
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("stack_grid").striped(true).show(ui, |ui| {
                for i in 0..32u16 {
                    let a = sp.wrapping_add(i * 2);
                    let word = match (bus.read_byte(a), bus.read_byte(a.wrapping_add(1))) {
                        (Some(lo), Some(hi)) => format!("{:04X}", u16::from_le_bytes([lo, hi])),
                        _ => "----".into(),
                    };
                    field(ui, &format!("{a:04X}"), word);
                }
            });
        });
    }
    fn ppu(&self, ui: &mut Ui, core: &Controller) {
        let p = &core.cpu.frontend_bus().ppu;
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("ppu_regs").striped(true).show(ui, |ui| {
                for (name, value) in [
                    ("LCDC", p.lcdc),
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
        let image = match self.tab {
            Tab::Tiles => {
                ui.weak("384 tiles · raw 2bpp indices · 8000–97FF");
                tile_image(&p.vram)
            }
            Tab::Background | Tab::Window => {
                let bit = if self.tab == Tab::Background {
                    0x08
                } else {
                    0x40
                };
                let map = if p.lcdc & bit == 0 { 0x1800 } else { 0x1C00 };
                ui.weak(format!(
                    "Map ${:04X} · BGP applied · full 256×256 map",
                    map + 0x8000
                ));
                map_image(&p.vram, map, p.lcdc & 0x10 != 0, p.bgp)
            }
            _ => return,
        };
        let size = egui::vec2(image.size[0] as f32 * 2.0, image.size[1] as f32 * 2.0);
        if let Some(tex) = self.texture.as_mut() {
            tex.set(image, TextureOptions::NEAREST);
        } else {
            self.texture = Some(ui.ctx().load_texture(
                "debug_vram",
                image,
                TextureOptions::NEAREST,
            ));
        }
        if let Some(tex) = &self.texture {
            egui::ScrollArea::both().show(ui, |ui| {
                ui.image((tex.id(), size));
            });
        }
    }
    fn oam(&mut self, ui: &mut Ui, core: &Controller) {
        let p = &core.cpu.frontend_bus().ppu;
        let height = if p.lcdc & 4 != 0 { 16 } else { 8 };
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
