// Pure SM83 disassembly; never reads through timed CPU memory access.
pub fn decode(op: u8, b: u8, c: u8, pc: u16) -> (u16, String) {
    let r = ["B", "C", "D", "E", "H", "L", "(HL)", "A"];
    let rp = ["BC", "DE", "HL", "SP"];
    let rp2 = ["BC", "DE", "HL", "AF"];
    let cc = ["NZ", "Z", "NC", "C"];
    let alu = [
        "ADD A,", "ADC A,", "SUB ", "SBC A,", "AND ", "XOR ", "OR ", "CP ",
    ];
    let x = op >> 6;
    let y = ((op >> 3) & 7) as usize;
    let z = (op & 7) as usize;
    let p = y / 2;
    let q = y % 2;
    let nn = u16::from_le_bytes([b, c]);
    let rel = pc.wrapping_add(2).wrapping_add_signed(b as i8 as i16);
    match x {
        0 => match z {
            0 => match y {
                0 => (1, "NOP".into()),
                1 => (3, format!("LD (${nn:04X}),SP")),
                2 => (2, "STOP".into()),
                3 => (2, format!("JR ${rel:04X}")),
                _ => (2, format!("JR {},${rel:04X}", cc[y - 4])),
            },
            1 => {
                if q == 0 {
                    (3, format!("LD {},${nn:04X}", rp[p]))
                } else {
                    (1, format!("ADD HL,{}", rp[p]))
                }
            }
            2 => {
                let a = ["(BC)", "(DE)", "(HL+)", "(HL-)"][p];
                (
                    1,
                    if q == 0 {
                        format!("LD {a},A")
                    } else {
                        format!("LD A,{a}")
                    },
                )
            }
            3 => (
                1,
                format!("{} {}", if q == 0 { "INC" } else { "DEC" }, rp[p]),
            ),
            4 => (1, format!("INC {}", r[y])),
            5 => (1, format!("DEC {}", r[y])),
            6 => (2, format!("LD {},${b:02X}", r[y])),
            _ => (
                1,
                ["RLCA", "RRCA", "RLA", "RRA", "DAA", "CPL", "SCF", "CCF"][y].into(),
            ),
        },
        1 => {
            if op == 0x76 {
                (1, "HALT".into())
            } else {
                (1, format!("LD {},{}", r[y], r[z]))
            }
        }
        2 => (1, format!("{}{}", alu[y], r[z])),
        _ => match z {
            0 => match y {
                0..=3 => (1, format!("RET {}", cc[y])),
                4 => (2, format!("LDH ($FF{b:02X}),A")),
                5 => (2, format!("ADD SP,{}", b as i8)),
                6 => (2, format!("LDH A,($FF{b:02X})")),
                _ => (2, format!("LD HL,SP{:+}", b as i8)),
            },
            1 => {
                if q == 0 {
                    (1, format!("POP {}", rp2[p]))
                } else {
                    (1, ["RET", "RETI", "JP HL", "LD SP,HL"][p].into())
                }
            }
            2 => match y {
                0..=3 => (3, format!("JP {},${nn:04X}", cc[y])),
                4 => (1, "LD ($FF00+C),A".into()),
                5 => (3, format!("LD (${nn:04X}),A")),
                6 => (1, "LD A,($FF00+C)".into()),
                _ => (3, format!("LD A,(${nn:04X})")),
            },
            3 => match y {
                0 => (3, format!("JP ${nn:04X}")),
                1 => {
                    let cy = ((b >> 3) & 7) as usize;
                    let cr = r[(b & 7) as usize];
                    let s = match b >> 6 {
                        0 => format!(
                            "{} {cr}",
                            ["RLC", "RRC", "RL", "RR", "SLA", "SRA", "SWAP", "SRL"][cy]
                        ),
                        1 => format!("BIT {cy},{cr}"),
                        2 => format!("RES {cy},{cr}"),
                        _ => format!("SET {cy},{cr}"),
                    };
                    (2, s)
                }
                6 => (1, "DI".into()),
                7 => (1, "EI".into()),
                _ => (1, format!("ILLEGAL ${op:02X}")),
            },
            4 => {
                if y < 4 {
                    (3, format!("CALL {},${nn:04X}", cc[y]))
                } else {
                    (1, format!("ILLEGAL ${op:02X}"))
                }
            }
            5 => {
                if q == 0 {
                    (1, format!("PUSH {}", rp2[p]))
                } else if p == 0 {
                    (3, format!("CALL ${nn:04X}"))
                } else {
                    (1, format!("ILLEGAL ${op:02X}"))
                }
            }
            6 => (2, format!("{}${b:02X}", alu[y])),
            _ => (1, format!("RST ${:02X}", y * 8)),
        },
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lengths_and_relative() {
        assert_eq!(decode(0x18, 0xFE, 0, 0x100), (2, "JR $0100".into()));
        assert_eq!(decode(0xCB, 0x7C, 0, 0), (2, "BIT 7,H".into()));
        assert_eq!(decode(0xCD, 0x34, 0x12, 0), (3, "CALL $1234".into()));
    }
    #[test]
    fn all_opcodes() {
        for op in 0..=255 {
            assert!((1..=3).contains(&decode(op, 0, 0, 0).0));
        }
    }
}
