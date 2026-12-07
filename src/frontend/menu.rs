use gpui::*;
actions!(
    frontend,
    [
        OpenRom,
        CloseRom,
        RunEmulation,
        PauseEmulation,
        StepInstruction,
        StepFrame,
        ResetEmulation,
        ToggleDebugger,
        ToggleDisplay,
        ToggleSerial,
        ToggleJoypad,
        ToggleTheme,
        QuitApp
    ]
);
actions!(
    frontend_speed,
    [
        Speed001, Speed025, Speed050, Speed075, Speed100, Speed125, Speed150, Speed175, Speed200,
        Speed225, Speed250, Speed275, Speed300, Speed325, Speed350, Speed375, Speed400
    ]
);
// Keep the original key assignments, including Cmd-5 Run and Cmd-6 Pause.
pub(super) fn install(cx: &mut App) {
    let m = if cfg!(target_os = "macos") {
        "cmd"
    } else {
        "ctrl"
    };
    cx.bind_keys([
        KeyBinding::new(&format!("{m}-o"), OpenRom, None),
        KeyBinding::new(&format!("{m}-5"), RunEmulation, None),
        KeyBinding::new(&format!("{m}-6"), PauseEmulation, None),
        KeyBinding::new(&format!("{m}-7"), StepInstruction, None),
        KeyBinding::new(&format!("{m}-8"), StepFrame, None),
        KeyBinding::new(&format!("{m}-9"), ResetEmulation, None),
        KeyBinding::new(&format!("{m}-d"), ToggleDebugger, None),
        KeyBinding::new(&format!("{m}-j"), ToggleJoypad, None),
        KeyBinding::new(&format!("{m}-l"), ToggleSerial, None),
        KeyBinding::new(&format!("{m}-q"), QuitApp, None),
    ]);
    cx.set_menus(vec![
        Menu {
            name: "rustedGB".into(),
            items: vec![MenuItem::action("Quit rustedGB", QuitApp)],
        },
        Menu {
            name: "File".into(),
            items: vec![
                MenuItem::action("Open ROM…", OpenRom),
                MenuItem::action("Close ROM", CloseRom),
            ],
        },
        Menu {
            name: "Emulation".into(),
            items: vec![
                MenuItem::action("Run", RunEmulation),
                MenuItem::action("Pause", PauseEmulation),
                MenuItem::action("Step Instruction", StepInstruction),
                MenuItem::action("Step Frame", StepFrame),
                MenuItem::action("Reset", ResetEmulation),
                MenuItem::submenu(Menu {
                    name: "Speed".into(),
                    items: vec![
                        MenuItem::action("0.01x", Speed001),
                        MenuItem::action("0.25x", Speed025),
                        MenuItem::action("0.5x", Speed050),
                        MenuItem::action("0.75x", Speed075),
                        MenuItem::action("1x", Speed100),
                        MenuItem::action("1.25x", Speed125),
                        MenuItem::action("1.5x", Speed150),
                        MenuItem::action("1.75x", Speed175),
                        MenuItem::action("2x", Speed200),
                        MenuItem::action("2.25x", Speed225),
                        MenuItem::action("2.5x", Speed250),
                        MenuItem::action("2.75x", Speed275),
                        MenuItem::action("3x", Speed300),
                        MenuItem::action("3.25x", Speed325),
                        MenuItem::action("3.5x", Speed350),
                        MenuItem::action("3.75x", Speed375),
                        MenuItem::action("4x", Speed400),
                    ],
                }),
            ],
        },
        Menu {
            name: "View".into(),
            items: vec![
                MenuItem::action("Debugger", ToggleDebugger),
                MenuItem::action("Detach / Dock Display", ToggleDisplay),
                MenuItem::action("Serial Console", ToggleSerial),
                MenuItem::action("Joypad", ToggleJoypad),
                MenuItem::separator(),
                MenuItem::action("Light / Dark Theme", ToggleTheme),
            ],
        },
    ]);
}
