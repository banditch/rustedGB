#[derive(Clone, Copy)]
pub enum Action {
    Open,
    Close,
    Run,
    Pause,
    Step,
    StepFrame,
    Reset,
    Speed(f64),
    Debug,
    Input,
    Serial,
    Quit,
}

#[cfg(target_os = "macos")]
mod native {
    use super::Action;
    use muda::{
        Menu, MenuEvent, MenuId, MenuItem, Submenu,
        accelerator::{Accelerator, Code, Modifiers},
    };
    pub struct NativeMenu {
        _menu: Menu,
        actions: Vec<(MenuId, Action)>,
    }
    impl NativeMenu {
        pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
            let menu = Menu::new();
            let mut actions = Vec::new();
            for (name, entries) in [
                (
                    "rustedGB",
                    vec![("Quit rustedGB", Action::Quit, Some(Code::KeyQ))],
                ),
                (
                    "File",
                    vec![
                        ("Open ROM…", Action::Open, Some(Code::KeyO)),
                        ("Close ROM", Action::Close, None),
                    ],
                ),
                (
                    "Emulation",
                    vec![
                        ("Run", Action::Run, Some(Code::Digit5)),
                        ("Pause", Action::Pause, Some(Code::Digit6)),
                        ("Reset", Action::Reset, Some(Code::Digit9)),
                        ("Speed 0.01x", Action::Speed(0.01), None),
                        ("Speed 0.25x", Action::Speed(0.25), None),
                        ("Speed 0.5x", Action::Speed(0.5), None),
                        ("Speed 0.75x", Action::Speed(0.75), None),
                        ("Speed 1x (Normal)", Action::Speed(1.0), None),
                        ("Speed 1.25x", Action::Speed(1.25), None),
                        ("Speed 1.5x", Action::Speed(1.5), None),
                        ("Speed 1.75x", Action::Speed(1.75), None),
                        ("Speed 2x", Action::Speed(2.0), None),
                        ("Speed 2.25x", Action::Speed(2.25), None),
                        ("Speed 2.5x", Action::Speed(2.5), None),
                        ("Speed 2.75x", Action::Speed(2.75), None),
                        ("Speed 3x", Action::Speed(3.0), None),
                        ("Speed 3.25x", Action::Speed(3.25), None),
                        ("Speed 3.5x", Action::Speed(3.5), None),
                        ("Speed 3.75x", Action::Speed(3.75), None),
                        ("Speed 4x", Action::Speed(4.0), None),
                    ],
                ),
                (
                    "Debug",
                    vec![
                        ("Show Debugger", Action::Debug, Some(Code::KeyD)),
                        ("Show Joypad", Action::Input, Some(Code::KeyJ)),
                        ("Show Serial Console", Action::Serial, Some(Code::KeyL)),
                        ("Step Instruction", Action::Step, Some(Code::Digit7)),
                        ("Step Frame", Action::StepFrame, Some(Code::Digit8)),
                    ],
                ),
            ] {
                let submenu = Submenu::new(name, true);
                for (title, action, key) in entries {
                    let item = MenuItem::new(
                        title,
                        true,
                        key.map(|k| Accelerator::new(Some(Modifiers::SUPER), k)),
                    );
                    submenu.append(&item)?;
                    actions.push((item.id().clone(), action));
                }
                menu.append(&submenu)?;
            }
            menu.init_for_nsapp();
            Ok(Self {
                _menu: menu,
                actions,
            })
        }
        pub fn poll(&self) -> Vec<Action> {
            let mut result = Vec::new();
            while let Ok(event) = MenuEvent::receiver().try_recv() {
                if let Some((_, action)) = self.actions.iter().find(|(id, _)| id == &event.id) {
                    result.push(*action);
                }
            }
            result
        }
    }
}
#[cfg(target_os = "macos")]
pub use native::NativeMenu;

// Used only when the native menu is unavailable, to avoid executing a shortcut twice.
pub fn execution_shortcut(ctx: &eframe::egui::Context) -> Option<Action> {
    use eframe::egui::{Key, Modifiers};
    for (key, action) in [
        (Key::J, Action::Input),
        (Key::L, Action::Serial),
        (Key::Num5, Action::Run),
        (Key::Num6, Action::Pause),
        (Key::Num7, Action::Step),
        (Key::Num8, Action::StepFrame),
        (Key::Num9, Action::Reset),
    ] {
        if ctx.input_mut(|input| input.consume_key(Modifiers::COMMAND, key)) {
            return Some(action);
        }
    }
    None
}
