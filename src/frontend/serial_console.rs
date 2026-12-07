use std::{collections::VecDeque, fmt::Write};

pub(super) fn format_output(bytes: &VecDeque<u8>, hex: bool) -> String {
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
