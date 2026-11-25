use super::*;

#[test]
fn test_default_registers() {
    let regs = Register::default();

    for i in 0..8 {
        assert_eq!(regs.get_reg(u3::new(i)), 0);
    }
}

#[test]
fn test_set_get_reg() {
    let mut regs = Register::default();

    regs.set_reg(u3::new(2), 0xAB);

    assert_eq!(regs.get_reg(u3::new(2)), 0xAB);
}

#[test]
fn test_set_get_pair() {
    let mut regs = Register::default();

    regs.set_pair(u3::new(2), 0xABCD);

    assert_eq!(regs.get_reg(u3::new(2)), 0xAB);
    assert_eq!(regs.get_reg(u3::new(3)), 0xCD);
    assert_eq!(regs.get_pair(u3::new(2)), 0xABCD);
}

#[test]
fn test_odd_pair_index() {
    let mut regs = Register::default();

    regs.set_pair(u3::new(3), 0x1234);

    assert_eq!(regs.get_pair(u3::new(2)), 0x1234);
    assert_eq!(regs.get_pair(u3::new(3)), 0x1234);
}

#[test]
fn test_last_pair() {
    let mut regs = Register::default();

    regs.set_pair(u3::new(6), 0xBEEF);

    assert_eq!(regs.get_reg(u3::new(6)), 0xBE);
    assert_eq!(regs.get_reg(u3::new(7)), 0xEF);
    assert_eq!(regs.get_pair(u3::new(7)), 0xBEEF);
}

#[test]
fn test_pair_isolation() {
    let mut regs = Register::default();

    regs.set_pair(u3::new(2), 0xABCD);
    regs.set_pair(u3::new(4), 0x1234);

    assert_eq!(regs.get_pair(u3::new(2)), 0xABCD);
    assert_eq!(regs.get_pair(u3::new(4)), 0x1234);
    assert_eq!(regs.get_pair(u3::new(6)), 0x0000);
}

#[test]
fn test_f_masking() {
    let mut regs = Register::default();

    regs.set_reg(u3::new(1), 0xFF);

    assert_eq!(regs.get_reg(u3::new(1)), 0xF0);
}

#[test]
fn test_af_masking() {
    let mut regs = Register::default();

    regs.set_pair(u3::new(0), 0x12FF);

    assert_eq!(regs.get_reg(u3::new(0)), 0x12);
    assert_eq!(regs.get_reg(u3::new(1)), 0xF0);
    assert_eq!(regs.get_pair(u3::new(0)), 0x12F0);
}

#[test]
fn test_pair_reflects_individual_changes() {
    let mut regs = Register::default();

    regs.set_pair(u3::new(6), 0x1234);
    regs.set_reg(u3::new(6), 0xAB);

    assert_eq!(regs.get_pair(u3::new(6)), 0xAB34);
}
