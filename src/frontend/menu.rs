#[derive(Clone, Copy)]
pub enum Action {
    Open,
    Close,
    Run,
    Pause,
    Step,
    StepFrame,
    Reset,
    Debug,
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
                        ("Run", Action::Run, None),
                        ("Pause", Action::Pause, None),
                        ("Reset", Action::Reset, None),
                    ],
                ),
                (
                    "Debug",
                    vec![
                        ("Show Debugger", Action::Debug, Some(Code::KeyD)),
                        ("Step Instruction", Action::Step, None),
                        ("Step Frame", Action::StepFrame, None),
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
