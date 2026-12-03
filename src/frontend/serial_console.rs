use super::controller::Controller;
use eframe::egui;
use std::{collections::VecDeque, fmt::Write};

pub struct SerialConsole {
    hex: bool,
    auto_scroll: bool,
}

impl Default for SerialConsole {
    fn default() -> Self {
        Self {
            hex: false,
            auto_scroll: true,
        }
    }
}

fn format_output(bytes: &VecDeque<u8>, hex: bool) -> String {
    let mut text = String::new();
    for (index, &byte) in bytes.iter().enumerate() {
        if hex {
            if index != 0 {
                text.push(if index % 16 == 0 { '\n' } else { ' ' });
            }
            let _ = write!(text, "{byte:02X}");
        } else {
            match byte {
                b'\n' | b'\t' => text.push(char::from(byte)),
                b'\r' => {
                    if bytes.get(index + 1) != Some(&b'\n') {
                        text.push('\n');
                    }
                }
                0x20..=0x7E => text.push(char::from(byte)),
                _ => text.push('.'),
            }
        }
    }
    text
}

impl SerialConsole {
    pub fn show(&mut self, ctx: &egui::Context, core: &mut Controller) {
        egui::TopBottomPanel::top("serial_toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.hex, false, "ASCII");
                ui.selectable_value(&mut self.hex, true, "Hex");
                ui.separator();
                ui.checkbox(&mut self.auto_scroll, "Auto-scroll");
                if ui.button("Clear").clicked() {
                    core.clear_serial_output();
                }
                if ui
                    .add_enabled(!core.serial_output.is_empty(), egui::Button::new("Copy"))
                    .clicked()
                {
                    ctx.copy_text(format_output(&core.serial_output, self.hex));
                }
                ui.label(format!("{} bytes", core.serial_output.len()));
            });
            let bus = core.cpu.frontend_bus();
            ui.monospace(format!(
                "SB: ${:02X}    SC: ${:02X}",
                bus.read_byte(0xFF01).unwrap_or(0xFF),
                bus.read_byte(0xFF02).unwrap_or(0xFF)
            ));
            if core.serial_dropped != 0 {
                ui.label(format!(
                    "{} older bytes discarded (64 KiB history limit)",
                    core.serial_dropped
                ));
            }
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            if core.serial_output.is_empty() {
                ui.weak("Waiting for serial output…");
            } else {
                egui::ScrollArea::both()
                    .id_salt("serial_output")
                    .stick_to_bottom(self.auto_scroll)
                    .show(ui, |ui| {
                        ui.monospace(format_output(&core.serial_output, self.hex));
                    });
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serial_console_ascii_format() {
        let bytes = VecDeque::from(vec![b'A', b'\r', b'\n', b'B', 0xFF, 0]);
        assert_eq!(format_output(&bytes, false), "A\nB..");
    }

    #[test]
    fn serial_console_hex_format() {
        let bytes = VecDeque::from(vec![0; 17]);
        assert_eq!(
            format_output(&bytes, true),
            format!("{}\n00", vec!["00"; 16].join(" "))
        );
    }
}
