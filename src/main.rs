mod bus;
mod cartridge;
mod cpu;
mod frontend;
mod reg;

fn main() -> eframe::Result<()> {
    frontend::run()
}
