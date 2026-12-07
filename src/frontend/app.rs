//! One emulation session, with independent native views. No hardware logic here.
use super::{
    controller::{InputConfig, JOYPAD_BUTTONS, Key, SPEEDS, key_label},
    menu::*,
    panels,
    runner::Runner,
    theme::Theme,
    windows,
};
use crate::bus::joy::Button;
use gpui::{prelude::*, *};
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Main,
    Display,
    Serial,
    Joypad,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Tab {
    Stack,
    Ppu,
    Timer,
    Tiles,
    Background,
    Window,
    Oam,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Edit {
    Memory,
    Disassembly,
    Breakpoint,
}
#[derive(Clone, Copy)]
pub(super) enum Cmd {
    Open,
    Close,
    Run,
    Pause,
    Step,
    Frame,
    Reset,
    Quit,
    Debug,
    Display,
    Serial,
    Joypad,
    Theme,
    Speed(f64),
    SpeedMenu,
    Page(i32),
    Address(u16),
    Select(u16),
    Follow,
    Edit(Edit),
    Break(u16),
    ClearBreaks,
    Tab(Tab),
    Remap(Button),
    ResetKeys,
    Hex,
    ClearSerial,
    CopySerial,
    AutoScroll,
    Tile(i32),
    SelectTile(usize),
    Grid,
    Zoom(u8),
}

pub(super) struct Session {
    pub runner: Runner,
    pub input: InputConfig,
    pub dark: bool,
    pub debug: bool,
    pub display: bool,
    pub serial: bool,
    pub joypad: bool,
    pub closed: bool,
    pub hex: bool,
    pub auto_scroll: bool,
    input_owner: Option<Kind>,
}
impl Session {
    fn new() -> Self {
        Self {
            runner: Runner::new(),
            input: InputConfig::default(),
            dark: false,
            debug: true,
            display: false,
            serial: false,
            joypad: false,
            closed: false,
            hex: false,
            auto_scroll: true,
            input_owner: None,
        }
    }
    pub fn is_open(&self, k: Kind) -> bool {
        match k {
            Kind::Main => !self.closed,
            Kind::Display => self.display,
            Kind::Serial => self.serial,
            Kind::Joypad => self.joypad,
        }
    }
    fn set_open(&mut self, k: Kind, value: bool) {
        match k {
            Kind::Main => self.closed = !value,
            Kind::Display => self.display = value,
            Kind::Serial => self.serial = value,
            Kind::Joypad => self.joypad = value,
        }
    }
    fn release(&mut self) {
        for b in JOYPAD_BUTTONS {
            self.input.set_pressed(b, false);
        }
        self.runner
            .core
            .sync_buttons(JOYPAD_BUTTONS.map(|b| (b, false)));
        self.input_owner = None;
    }
    fn key(&mut self, k: Key, down: bool, owner: Kind) {
        if down && self.input_owner != Some(owner) {
            self.release();
            self.input_owner = Some(owner);
        }
        for b in JOYPAD_BUTTONS {
            if self.input.key_for(b) == k {
                self.input.set_pressed(b, down);
            }
        }
        let states = JOYPAD_BUTTONS.map(|b| (b, self.input.is_pressed(b)));
        self.runner.core.sync_buttons(states);
    }
}
pub(super) type Shared = Rc<RefCell<Session>>;
pub(super) struct View {
    pub session: Shared,
    pub kind: Kind,
    focus: FocusHandle,
    pub address: u16,
    pub selected: Option<u16>,
    pub disassembly: Option<u16>,
    pub tab: Tab,
    pub edit: Option<Edit>,
    pub entry: String,
    pub speed_menu: bool,
    pub tile: usize,
    pub grid: bool,
    pub zoom: u8,
    _activation: Subscription,
    pub upper_height: f32,
    drag: Option<(f32, f32)>,
    last_debug: bool,
    pub serial_scroll: ScrollHandle,
    pub disassembly_scroll: ScrollHandle,
    pub last_pc: Option<u16>,
}
impl View {
    fn new(session: Shared, kind: Kind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window);
        let activation = cx.observe_window_activation(window, |v, window, cx| {
            if !window.is_window_active() {
                let mut s = v.session.borrow_mut();
                if s.input_owner == Some(v.kind) {
                    s.release();
                }
                v.drag = None;
            } else {
                v.focus.focus(window);
            }
            cx.notify();
            cx.refresh_windows();
        });
        Self {
            session,
            kind,
            focus,
            address: 0xc000,
            selected: None,
            disassembly: None,
            tab: Tab::Stack,
            edit: None,
            entry: String::new(),
            speed_menu: false,
            tile: 0,
            grid: false,
            zoom: 0,
            _activation: activation,
            upper_height: 314.,
            drag: None,
            last_debug: true,
            serial_scroll: ScrollHandle::new(),
            disassembly_scroll: ScrollHandle::new(),
            last_pc: None,
        }
    }
    pub fn control(
        &self,
        t: Theme,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        active: bool,
        cmd: Cmd,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        t.button(id, label, active)
            .on_click(cx.listener(move |v, _, w, cx| v.command(cmd, w, cx)))
    }
    fn toggle_window(&mut self, k: Kind, cx: &mut Context<Self>) {
        let open = self.session.borrow().is_open(k);
        if open {
            let mut s = self.session.borrow_mut();
            if s.input_owner == Some(k) {
                s.release();
            }
            s.set_open(k, false);
        } else {
            open_window(self.session.clone(), k, cx);
        }
    }
    pub fn command(&mut self, cmd: Cmd, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            Cmd::Open => {
                {
                    let mut s = self.session.borrow_mut();
                    s.release();
                    s.runner.core.pause();
                    s.runner.reset_clock();
                }

                let receiver = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: Some("Open Game Boy ROM".into()),
                });

                let session = self.session.clone();

                cx.spawn(async move |_, cx| {
                    let result = receiver.await;

                    let _ = cx.update(|app| {
                        let mut s = session.borrow_mut();

                        if let Ok(Ok(Some(paths))) = result {
                            if let Some(path) = paths.first() {
                                if s.runner.core.load(path) {
                                    s.runner.core.run();
                                }
                            }
                        }

                        s.runner.reset_clock();

                        drop(s);

                        app.refresh_windows();
                    });
                })
                .detach();
            }
            Cmd::Display => self.toggle_window(Kind::Display, cx),
            Cmd::Serial => self.toggle_window(Kind::Serial, cx),
            Cmd::Joypad => self.toggle_window(Kind::Joypad, cx),
            Cmd::Page(d) => self.address = (i32::from(self.address) + d).clamp(0, 0xff00) as u16,
            Cmd::Address(a) => {
                self.address = (a & 0xfff0).min(0xff00);
                self.selected = Some(a);
            }
            Cmd::Select(a) => self.selected = Some(a),
            Cmd::Follow => {
                self.disassembly = None;
                self.disassembly_scroll.set_offset(point(px(0.), px(0.)));
            }
            Cmd::Edit(e) => {
                self.edit = Some(e);
                self.entry.clear();
                self.session.borrow_mut().release();
            }
            Cmd::Tab(t) => self.tab = t,
            Cmd::SpeedMenu => self.speed_menu = !self.speed_menu,
            Cmd::Tile(d) => self.tile = (self.tile as i32 + d).clamp(0, 383) as usize,
            Cmd::SelectTile(tile) => self.tile = tile.min(383),
            Cmd::Grid => self.grid = !self.grid,
            Cmd::Zoom(z) => self.zoom = z,
            _ => {
                let mut s = self.session.borrow_mut();
                match cmd {
                    Cmd::Quit => {
                        if s.runner.core.save_battery_state() {
                            s.release();
                            s.runner.core.pause();
                            s.closed = true;
                            drop(s);
                            cx.quit();
                            return;
                        }
                        let error = s.runner.core.message.clone();
                        drop(s);
                        rfd::MessageDialog::new()
                            .set_title("Battery save failed")
                            .set_description(&error)
                            .show();
                        cx.refresh_windows();
                        return;
                    }
                    Cmd::Close => {
                        s.release();
                        s.runner.core.close_rom();
                        s.runner.reset_clock();
                    }
                    Cmd::Run => {
                        s.runner.core.run();
                        s.runner.reset_clock();
                    }
                    Cmd::Pause => {
                        s.runner.core.pause();
                        s.runner.reset_clock();
                    }
                    Cmd::Step => {
                        s.runner.core.step();
                        s.runner.reset_clock();
                    }
                    Cmd::Frame => {
                        s.runner.core.step_frame();
                        s.runner.reset_clock();
                    }
                    Cmd::Reset => {
                        s.runner.core.reset();
                        s.runner.reset_clock();
                    }
                    Cmd::Speed(v) => {
                        s.runner.core.set_speed(v);
                        s.runner.reset_clock();
                        self.speed_menu = false;
                    }
                    Cmd::Debug => s.debug = !s.debug,
                    Cmd::Theme => s.dark = !s.dark,
                    Cmd::Break(a) => {
                        if !s.runner.core.breakpoints.remove(&a) {
                            s.runner.core.breakpoints.insert(a);
                        }
                    }
                    Cmd::ClearBreaks => s.runner.core.breakpoints.clear(),
                    Cmd::Remap(b) => {
                        s.release();
                        s.input.remapping = Some(b);
                    }
                    Cmd::ResetKeys => {
                        s.release();
                        s.input.reset_defaults();
                    }
                    Cmd::Hex => s.hex = !s.hex,
                    Cmd::ClearSerial => s.runner.core.clear_serial_output(),
                    Cmd::AutoScroll => s.auto_scroll = !s.auto_scroll,
                    Cmd::CopySerial => cx.write_to_clipboard(ClipboardItem::new_string(
                        super::serial_console::format_output(&s.runner.core.serial_output, s.hex),
                    )),
                    _ => {}
                }
            }
        }
        self.focus.focus(window);
        cx.notify();
        cx.refresh_windows();
    }
    fn key_down(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        if k.modifiers.platform || k.modifiers.control || k.modifiers.alt {
            return;
        }
        if k.key == "escape" && self.speed_menu {
            self.speed_menu = false;
            cx.notify();
            return;
        }
        if let Some(edit) = self.edit {
            match k.key.as_str() {
                "escape" => self.edit = None,
                "backspace" => {
                    self.entry.pop();
                }
                "enter" => {
                    if let Some(a) = panels::hex_input(&self.entry) {
                        match edit {
                            Edit::Memory => {
                                self.address = (a & 0xfff0).min(0xff00);
                                self.selected = Some(a);
                            }
                            Edit::Disassembly => {
                                self.disassembly = Some(a);
                                self.disassembly_scroll.set_offset(point(px(0.), px(0.)));
                            }
                            Edit::Breakpoint => {
                                self.session.borrow_mut().runner.core.breakpoints.insert(a);
                            }
                        }
                        self.edit = None;
                    }
                }
                v if v.len() == 1
                    && v.bytes().all(|b| b.is_ascii_hexdigit())
                    && self.entry.len() < 4 =>
                {
                    self.entry.push_str(v)
                }
                _ => {}
            }
        } else {
            let mut s = self.session.borrow_mut();
            if let Some(b) = s.input.remapping {
                if k.key == "escape" {
                    s.input.remapping = None;
                } else if !e.is_held && !k.modifiers.shift {
                    if let Some(key) = key_from_gpui(&k.key) {
                        s.input.set_binding(b, key);
                        s.input.remapping = None;
                    }
                }
            } else if self.kind != Kind::Serial && !e.is_held {
                if let Some(key) = key_from_gpui(&k.key) {
                    s.key(key, true, self.kind);
                }
            }
        }
        cx.notify();
        cx.refresh_windows();
    }
    fn key_up(&mut self, e: &KeyUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        let mut s = self.session.borrow_mut();
        if s.input_owner == Some(self.kind) {
            if let Some(k) = key_from_gpui(&e.keystroke.key) {
                s.key(k, false, self.kind);
            }
        }
        drop(s);
        cx.notify();
        cx.refresh_windows();
    }
    fn main_body(&self, s: &Session, t: Theme, cx: &Context<Self>) -> Div {
        let c = &s.runner.core;
        let mut toolbar = t.bar();
        for (id, label, cmd, active) in [
            ("open", "Open", Cmd::Open, false),
            ("run", "Run", Cmd::Run, c.running),
            ("pause", "Pause", Cmd::Pause, !c.running),
            ("step", "Step", Cmd::Step, false),
            ("frame", "Frame", Cmd::Frame, false),
            ("reset", "Reset", Cmd::Reset, false),
            ("debug", "Debug", Cmd::Debug, s.debug),
            ("display", "Display ↗", Cmd::Display, s.display),
            ("serial", "Serial", Cmd::Serial, s.serial),
            ("joy", "Joypad", Cmd::Joypad, s.joypad),
        ] {
            if s.debug
                || matches!(
                    cmd,
                    Cmd::Open | Cmd::Run | Cmd::Pause | Cmd::Debug | Cmd::Display
                )
            {
                toolbar = toolbar.child(self.control(t, id, label, active, cmd, cx));
            }
        }
        toolbar = toolbar.child(div().flex_1()).child(self.control(
            t,
            "speed",
            format!("{} ▾", super::controller::speed_label(c.speed)),
            self.speed_menu,
            Cmd::SpeedMenu,
            cx,
        ));
        let mut body = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(toolbar);
        if self.speed_menu {
            body = body.child(deferred(
                t.panel()
                    .absolute()
                    .top(px(23.))
                    .right(px(2.))
                    .w(px(112.))
                    .shadow_md()
                    .children(SPEEDS.iter().enumerate().map(|(i, &v)| {
                        self.control(
                            t,
                            ("speed", i),
                            super::controller::speed_label(v),
                            c.speed == v,
                            Cmd::Speed(v),
                            cx,
                        )
                    })),
            ));
        }
        if let Some(e) = self.edit {
            body = body.child(t.bar().child(t.mono(format!(
                "{}: {}_   Enter to apply · Esc to cancel",
                match e {
                    Edit::Memory => "Memory address",
                    Edit::Disassembly => "Disassembly address",
                    Edit::Breakpoint => "Breakpoint address",
                },
                self.entry
            ))));
        }
        if s.debug {
            let mut upper = div()
                .flex()
                .h(px(self.upper_height))
                .flex_none()
                .gap(px(2.))
                .min_h_0()
                .child(panels::disassembly(self, c, t, cx))
                .child(panels::processor(self, c, t, cx));
            if !s.display {
                upper = upper.child(
                    t.panel()
                        .w(px(324.))
                        .flex_none()
                        .child(
                            t.bar()
                                .child("Display")
                                .child(div().flex_1())
                                .child(self.control(t, "detach", "↗", false, Cmd::Display, cx)),
                        )
                        .child(windows::display_surface(c)),
                );
            }
            body = body
                .child(upper)
                .child(
                    div()
                        .id("splitter")
                        .h(px(5.))
                        .flex_none()
                        .bg(rgb(t.line))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|v, e: &MouseDownEvent, _, cx| {
                                v.drag = Some((e.position.y.into(), v.upper_height));
                                cx.notify();
                            }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .gap(px(2.))
                        .child(panels::memory(self, c, t, cx))
                        .child(panels::inspectors(self, c, t, cx)),
                );
        } else if !s.display {
            body = body.child(windows::display_surface(c));
        } else {
            body = body.child(
                t.panel()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(self.control(
                        t,
                        "dock",
                        "Dock Game Boy display",
                        false,
                        Cmd::Display,
                        cx,
                    )),
            );
        }
        let rom = c
            .rom
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "No ROM".into());
        let status = if c.cpu.frontend_status().2 {
            "STOP"
        } else if c.running {
            "Running"
        } else {
            "Paused"
        };
        body.child(
            t.bar()
                .justify_between()
                .child(t.mono(format!(
                    "{rom} | {status} | {}",
                    if c.message == status { "" } else { &c.message }
                )))
                .child(t.mono(format!(
                    "PC {:04X} | Steps {} | T {} | Frames {} | {:.2} FPS | {:.3}×",
                    c.cpu.frontend_pc(),
                    c.steps,
                    c.cycles,
                    c.frames,
                    s.runner.fps,
                    s.runner.speed
                ))),
        )
    }
}
impl Render for View {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shared = self.session.clone();
        let mut s = shared.borrow_mut();
        if s.closed || !s.is_open(self.kind) {
            window.remove_window();
            return div().into_any_element();
        }
        if !window.is_window_active() && s.input_owner == Some(self.kind) {
            s.release();
        }
        if self.kind == Kind::Main && s.debug != self.last_debug {
            self.last_debug = s.debug;
            window.resize(if s.debug {
                size(px(1120.), px(780.))
            } else {
                size(px(580.), px(540.))
            });
        }
        if self.disassembly.is_none() && self.last_pc != Some(s.runner.core.cpu.frontend_pc()) {
            self.last_pc = Some(s.runner.core.cpu.frontend_pc());
            self.disassembly_scroll.set_offset(point(px(0.), px(0.)));
        }
        let t = Theme::new(s.dark);
        let content = match self.kind {
            Kind::Main => self.main_body(&s, t, cx).into_any_element(),
            Kind::Display => windows::display(self, &s, t, cx).into_any_element(),
            Kind::Serial => windows::serial(self, &s, t, cx).into_any_element(),
            Kind::Joypad => windows::joypad(self, &s, t, cx).into_any_element(),
        };
        t.root()
            .id("root")
            .track_focus(&self.focus)
            .on_action(cx.listener(|v, _: &OpenRom, w, cx| v.command(Cmd::Open, w, cx)))
            .on_action(cx.listener(|v, _: &CloseRom, w, cx| v.command(Cmd::Close, w, cx)))
            .on_action(cx.listener(|v, _: &RunEmulation, w, cx| v.command(Cmd::Run, w, cx)))
            .on_action(cx.listener(|v, _: &PauseEmulation, w, cx| v.command(Cmd::Pause, w, cx)))
            .on_action(cx.listener(|v, _: &StepInstruction, w, cx| v.command(Cmd::Step, w, cx)))
            .on_action(cx.listener(|v, _: &StepFrame, w, cx| v.command(Cmd::Frame, w, cx)))
            .on_action(cx.listener(|v, _: &ResetEmulation, w, cx| v.command(Cmd::Reset, w, cx)))
            .on_action(cx.listener(|v, _: &ToggleDebugger, w, cx| v.command(Cmd::Debug, w, cx)))
            .on_action(cx.listener(|v, _: &ToggleDisplay, w, cx| v.command(Cmd::Display, w, cx)))
            .on_action(cx.listener(|v, _: &ToggleSerial, w, cx| v.command(Cmd::Serial, w, cx)))
            .on_action(cx.listener(|v, _: &ToggleJoypad, w, cx| v.command(Cmd::Joypad, w, cx)))
            .on_action(cx.listener(|v, _: &ToggleTheme, w, cx| v.command(Cmd::Theme, w, cx)))
            .on_action(cx.listener(|v, _: &QuitApp, w, cx| v.command(Cmd::Quit, w, cx)))
            .on_action(cx.listener(|v, _: &Speed001, w, cx| v.command(Cmd::Speed(0.01), w, cx)))
            .on_action(cx.listener(|v, _: &Speed025, w, cx| v.command(Cmd::Speed(0.25), w, cx)))
            .on_action(cx.listener(|v, _: &Speed050, w, cx| v.command(Cmd::Speed(0.5), w, cx)))
            .on_action(cx.listener(|v, _: &Speed075, w, cx| v.command(Cmd::Speed(0.75), w, cx)))
            .on_action(cx.listener(|v, _: &Speed100, w, cx| v.command(Cmd::Speed(1.0), w, cx)))
            .on_action(cx.listener(|v, _: &Speed125, w, cx| v.command(Cmd::Speed(1.25), w, cx)))
            .on_action(cx.listener(|v, _: &Speed150, w, cx| v.command(Cmd::Speed(1.5), w, cx)))
            .on_action(cx.listener(|v, _: &Speed175, w, cx| v.command(Cmd::Speed(1.75), w, cx)))
            .on_action(cx.listener(|v, _: &Speed200, w, cx| v.command(Cmd::Speed(2.0), w, cx)))
            .on_action(cx.listener(|v, _: &Speed225, w, cx| v.command(Cmd::Speed(2.25), w, cx)))
            .on_action(cx.listener(|v, _: &Speed250, w, cx| v.command(Cmd::Speed(2.5), w, cx)))
            .on_action(cx.listener(|v, _: &Speed275, w, cx| v.command(Cmd::Speed(2.75), w, cx)))
            .on_action(cx.listener(|v, _: &Speed300, w, cx| v.command(Cmd::Speed(3.0), w, cx)))
            .on_action(cx.listener(|v, _: &Speed325, w, cx| v.command(Cmd::Speed(3.25), w, cx)))
            .on_action(cx.listener(|v, _: &Speed350, w, cx| v.command(Cmd::Speed(3.5), w, cx)))
            .on_action(cx.listener(|v, _: &Speed375, w, cx| v.command(Cmd::Speed(3.75), w, cx)))
            .on_action(cx.listener(|v, _: &Speed400, w, cx| v.command(Cmd::Speed(4.0), w, cx)))
            .on_key_down(cx.listener(Self::key_down))
            .on_key_up(cx.listener(Self::key_up))
            .on_mouse_move(cx.listener(|v, e: &MouseMoveEvent, w, cx| {
                if let Some((start, h)) = v.drag {
                    let y: f32 = e.position.y.into();
                    let height: f32 = w.viewport_size().height.into();
                    v.upper_height = (h + y - start).clamp(170., (height - 240.).max(170.));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|v, _, _, cx| {
                    v.drag = None;
                    cx.notify();
                }),
            )
            .child(content)
            .into_any_element()
    }
}
fn key_from_gpui(key: &str) -> Option<Key> {
    InputConfig::supported_keys()
        .iter()
        .copied()
        .find(|k| match k {
            Key::ArrowRight => key == "right",
            Key::ArrowLeft => key == "left",
            Key::ArrowUp => key == "up",
            Key::ArrowDown => key == "down",
            Key::Num0
            | Key::Num1
            | Key::Num2
            | Key::Num3
            | Key::Num4
            | Key::Num5
            | Key::Num6
            | Key::Num7
            | Key::Num8
            | Key::Num9 => key_label(*k) == key,
            _ => format!("{k:?}").eq_ignore_ascii_case(key),
        })
}
fn open_window(session: Shared, kind: Kind, cx: &mut App) {
    let (title, w, h) = match kind {
        Kind::Main => ("rustedGB", 1120., 780.),
        Kind::Display => ("rustedGB — Display", 480., 432.),
        Kind::Serial => ("rustedGB — Serial", 680., 360.),
        Kind::Joypad => ("rustedGB — Joypad", 360., 280.),
    };
    let bounds = Bounds::centered(None, size(px(w), px(h)), cx);
    session.borrow_mut().set_open(kind, true);
    let child = session.clone();
    let result = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        },
        move |window, cx| {
            window.set_window_title(title);
            let close = child.clone();
            window.on_window_should_close(cx, move |_, cx| {
                let mut s = close.borrow_mut();
                if kind == Kind::Main {
                    if !s.runner.core.save_battery_state() {
                        let error = s.runner.core.message.clone();
                        drop(s);
                        rfd::MessageDialog::new()
                            .set_title("Battery save failed")
                            .set_description(&error)
                            .show();
                        return false;
                    }
                    s.runner.core.pause();
                }
                if s.input_owner == Some(kind) {
                    s.release();
                }
                s.set_open(kind, false);
                drop(s);
                cx.refresh_windows();
                true
            });
            cx.new(|cx| View::new(child, kind, window, cx))
        },
    );
    if result.is_err() {
        session.borrow_mut().set_open(kind, false);
    }
}
pub fn run() {
    Application::new().run(|cx: &mut App| {
        super::menu::install(cx);
        let session = Rc::new(RefCell::new(Session::new()));
        open_window(session.clone(), Kind::Main, cx);
        super::runner::start(session, cx);
        cx.activate(true);
    });
}
