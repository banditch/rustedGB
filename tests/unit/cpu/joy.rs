use super::{Button, Joypad};

#[test]
fn default_state() {
    let joypad = Joypad::default();

    assert_eq!(joypad.read(), 0xFF);
}

#[test]
fn select_directions() {
    let mut joypad = Joypad::default();

    assert!(!joypad.write(0x20));
    assert_eq!(joypad.read(), 0xEF);
}

#[test]
fn select_buttons() {
    let mut joypad = Joypad::default();

    assert!(!joypad.write(0x10));
    assert_eq!(joypad.read(), 0xDF);
}

#[test]
fn select_both_groups() {
    let mut joypad = Joypad::default();

    assert!(!joypad.write(0x00));
    assert_eq!(joypad.read(), 0xCF);
}

#[test]
fn select_neither_group() {
    let mut joypad = Joypad::default();

    joypad.write(0x00);

    assert!(!joypad.write(0x30));
    assert_eq!(joypad.read(), 0xFF);
}

#[test]
fn write_ignores_non_selection_bits() {
    let mut joypad = Joypad::default();

    for value in 0u8..=255 {
        assert!(!joypad.write(value));

        assert_eq!(joypad.read(), 0xCF | (value & 0x30));
    }
}

#[test]
fn upper_bits_are_always_set() {
    let mut joypad = Joypad::default();

    for value in 0u8..=255 {
        joypad.write(value);

        assert_eq!(joypad.read() & 0xC0, 0xC0);
    }
}

#[test]
fn press_right() {
    let mut joypad = Joypad::default();

    joypad.write(0x20);

    assert!(joypad.press(Button::Right));
    assert_eq!(joypad.read(), 0xEE);
}

#[test]
fn press_left() {
    let mut joypad = Joypad::default();

    joypad.write(0x20);

    assert!(joypad.press(Button::Left));
    assert_eq!(joypad.read(), 0xED);
}

#[test]
fn press_up() {
    let mut joypad = Joypad::default();

    joypad.write(0x20);

    assert!(joypad.press(Button::Up));
    assert_eq!(joypad.read(), 0xEB);
}

#[test]
fn press_down() {
    let mut joypad = Joypad::default();

    joypad.write(0x20);

    assert!(joypad.press(Button::Down));
    assert_eq!(joypad.read(), 0xE7);
}

#[test]
fn press_a() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    assert!(joypad.press(Button::A));
    assert_eq!(joypad.read(), 0xDE);
}

#[test]
fn press_b() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    assert!(joypad.press(Button::B));
    assert_eq!(joypad.read(), 0xDD);
}

#[test]
fn press_select() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    assert!(joypad.press(Button::Select));
    assert_eq!(joypad.read(), 0xDB);
}

#[test]
fn press_start() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    assert!(joypad.press(Button::Start));
    assert_eq!(joypad.read(), 0xD7);
}

#[test]
fn release_all_direction_buttons() {
    let mut joypad = Joypad::default();

    joypad.write(0x20);

    for button in [Button::Right, Button::Left, Button::Up, Button::Down] {
        joypad.press(button);
    }

    assert_eq!(joypad.read(), 0xE0);

    joypad.release(Button::Right);
    assert_eq!(joypad.read(), 0xE1);

    joypad.release(Button::Left);
    assert_eq!(joypad.read(), 0xE3);

    joypad.release(Button::Up);
    assert_eq!(joypad.read(), 0xE7);

    joypad.release(Button::Down);
    assert_eq!(joypad.read(), 0xEF);
}

#[test]
fn release_all_action_buttons() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    for button in [Button::A, Button::B, Button::Select, Button::Start] {
        joypad.press(button);
    }

    assert_eq!(joypad.read(), 0xD0);

    joypad.release(Button::A);
    assert_eq!(joypad.read(), 0xD1);

    joypad.release(Button::B);
    assert_eq!(joypad.read(), 0xD3);

    joypad.release(Button::Select);
    assert_eq!(joypad.read(), 0xD7);

    joypad.release(Button::Start);
    assert_eq!(joypad.read(), 0xDF);
}

#[test]
fn multiple_directions_pressed() {
    let mut joypad = Joypad::default();

    joypad.write(0x20);

    assert!(joypad.press(Button::Right));
    assert!(joypad.press(Button::Up));

    assert_eq!(joypad.read(), 0xEA);
}

#[test]
fn multiple_action_buttons_pressed() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    assert!(joypad.press(Button::A));
    assert!(joypad.press(Button::Start));

    assert_eq!(joypad.read(), 0xD6);
}

#[test]
fn press_without_selected_group() {
    let mut joypad = Joypad::default();

    assert!(!joypad.press(Button::A));
    assert_eq!(joypad.read(), 0xFF);
}

#[test]
fn press_unselected_action_button() {
    let mut joypad = Joypad::default();

    joypad.write(0x20);

    assert!(!joypad.press(Button::A));
    assert_eq!(joypad.read(), 0xEF);
}

#[test]
fn press_unselected_direction_button() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    assert!(!joypad.press(Button::Right));
    assert_eq!(joypad.read(), 0xDF);
}

#[test]
fn repeated_press_does_not_interrupt() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    assert!(joypad.press(Button::A));
    assert!(!joypad.press(Button::A));
    assert!(!joypad.press(Button::A));

    assert_eq!(joypad.read(), 0xDE);
}

#[test]
fn repress_after_release_interrupts() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);

    assert!(joypad.press(Button::A));

    joypad.release(Button::A);
    assert_eq!(joypad.read(), 0xDF);

    assert!(joypad.press(Button::A));
    assert_eq!(joypad.read(), 0xDE);
}

#[test]
fn repeated_release_preserves_state() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);
    joypad.press(Button::A);

    joypad.release(Button::A);
    joypad.release(Button::A);

    assert_eq!(joypad.read(), 0xDF);
}

#[test]
fn selecting_pressed_button_requests_interrupt() {
    let mut joypad = Joypad::default();

    assert!(!joypad.press(Button::A));
    assert_eq!(joypad.read(), 0xFF);

    assert!(joypad.write(0x10));
    assert_eq!(joypad.read(), 0xDE);
}

#[test]
fn deselecting_pressed_button_does_not_interrupt() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);
    joypad.press(Button::A);

    assert!(!joypad.write(0x30));
    assert_eq!(joypad.read(), 0xFF);
}

#[test]
fn rewriting_selection_does_not_interrupt() {
    let mut joypad = Joypad::default();

    joypad.write(0x10);
    joypad.press(Button::A);

    assert!(!joypad.write(0x10));
    assert_eq!(joypad.read(), 0xDE);
}

#[test]
fn both_groups_share_output_lines() {
    let mut joypad = Joypad::default();

    joypad.write(0x00);

    assert!(joypad.press(Button::Right));
    assert_eq!(joypad.read(), 0xCE);

    assert!(!joypad.press(Button::A));
    assert_eq!(joypad.read(), 0xCE);

    joypad.release(Button::Right);
    assert_eq!(joypad.read(), 0xCE);

    joypad.release(Button::A);
    assert_eq!(joypad.read(), 0xCF);
}

#[test]
fn switching_groups_detects_new_falling_edge() {
    let mut joypad = Joypad::default();

    joypad.write(0x20);

    assert!(joypad.press(Button::Right));
    assert!(!joypad.press(Button::B));

    assert_eq!(joypad.read(), 0xEE);

    assert!(joypad.write(0x10));
    assert_eq!(joypad.read(), 0xDD);
}
