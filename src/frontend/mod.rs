mod app;
mod audio;
mod controller;
mod disassembler;
mod menu;
mod panels;
mod serial_console;
mod video;

pub fn run() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("rustedGB")
            .with_inner_size([480.0, 432.0])
            .with_min_inner_size([160.0, 144.0]),
        ..Default::default()
    };
    eframe::run_native(
        "rustedGB",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}
