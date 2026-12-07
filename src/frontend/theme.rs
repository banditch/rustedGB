use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
pub(super) struct Theme {
    pub bg: u32,
    pub panel: u32,
    pub bar: u32,
    pub line: u32,
    pub text: u32,
    pub muted: u32,
    pub selected: u32,
    pub accent: u32,
    pub good: u32,
    pub bad: u32,
    pub both: u32,
}
impl Theme {
    pub fn new(dark: bool) -> Self {
        if dark {
            Self {
                bg: 0x202327,
                panel: 0x181b1f,
                bar: 0x2a2e33,
                line: 0x41464c,
                text: 0xd9dce1,
                muted: 0x9ca5af,
                selected: 0x30465e,
                accent: 0x9cc8f4,
                good: 0x86cba0,
                bad: 0xec8585,
                both: 0x504366,
            }
        } else {
            Self {
                bg: 0xe9eaec,
                panel: 0xfcfcfd,
                bar: 0xe0e2e5,
                line: 0xbfc4cb,
                text: 0x242931,
                muted: 0x626b77,
                selected: 0xd3e5f7,
                accent: 0x23588c,
                good: 0x26764b,
                bad: 0xb52f38,
                both: 0xe1d6f2,
            }
        }
    }
    pub fn root(self) -> Div {
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(self.bg))
            .text_color(rgb(self.text))
            .text_size(px(12.))
    }
    pub fn bar(self) -> Div {
        div()
            .flex()
            .items_center()
            .h(px(23.))
            .flex_none()
            .px_1()
            .gap_1()
            .bg(rgb(self.bar))
            .border_b_1()
            .border_color(rgb(self.line))
    }
    pub fn heading(self, text: impl Into<SharedString>) -> Div {
        self.bar().child(text.into())
    }
    pub fn panel(self) -> Div {
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .min_w_0()
            .bg(rgb(self.panel))
            .border_1()
            .border_color(rgb(self.line))
    }
    pub fn button(
        self,
        id: impl Into<ElementId>,
        text: impl Into<SharedString>,
        selected: bool,
    ) -> Stateful<Div> {
        div()
            .id(id)
            .flex_none()
            .h(px(21.))
            .px_1()
            .flex()
            .items_center()
            .cursor_pointer()
            .border_1()
            .border_color(rgb(if selected { self.accent } else { self.bar }))
            .bg(rgb(if selected { self.selected } else { self.bar }))
            .hover(move |d| d.bg(rgb(self.selected)))
            .child(text.into())
    }
    pub fn scroll(self, id: &'static str) -> Stateful<Div> {
        div()
            .id(id)
            .flex_1()
            .min_h_0()
            .min_w_0()
            .overflow_scroll()
            .flex()
            .flex_col()
    }
    pub fn mono(self, text: impl Into<SharedString>) -> Div {
        div()
            .font_family("Menlo")
            .text_size(px(11.))
            .child(text.into())
    }
    pub fn field(self, name: &str, value: impl Into<SharedString>) -> Div {
        div()
            .flex()
            .items_center()
            .h(px(18.))
            .flex_none()
            .px_1()
            .justify_between()
            .child(self.mono(name.to_owned()).text_color(rgb(self.muted)))
            .child(self.mono(value))
    }
}
