use super::*;
use std::io::ErrorKind;
use tempfile::tempdir;

// Helpers

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}

fn halted_rtc() -> RTCStr {
    let mut rtc = RTCStr::default();
    rtc.current.halt = true;
    rtc
}

fn latch(rtc: &mut RTCStr) {
    rtc.latch(0x00);
    rtc.latch(0x01);
}

fn total_seconds(reg: &RTCReg) -> u64 {
    reg.days as u64 * 86400 + reg.hours as u64 * 3600 + reg.minutes as u64 * 60 + reg.seconds as u64
}

fn assert_registers_equal(a: &RTCReg, b: &RTCReg) {
    assert_eq!(a.seconds, b.seconds);
    assert_eq!(a.minutes, b.minutes);
    assert_eq!(a.hours, b.hours);
    assert_eq!(a.days, b.days);
    assert_eq!(a.halt, b.halt);
    assert_eq!(a.carry, b.carry);
}

// Initialization

#[test]
fn test_rtc_default_registers() {
    let rtc = RTCStr::default();

    assert_registers_equal(&rtc.current, &RTCReg::default());

    assert_registers_equal(&rtc.latched, &RTCReg::default());

    assert_eq!(rtc.latch_val, 0xFF);
}

#[test]
fn test_rtc_initial_timestamp() {
    let before = now();
    let rtc = RTCStr::default();
    let after = now();

    assert!(rtc.last_update >= before);
    assert!(rtc.last_update <= after);
}

// Time tracking

#[test]
fn test_rtc_seconds_accumulation() {
    let mut rtc = RTCStr::default();

    rtc.current.seconds = 10;
    rtc.last_update = now() - Duration::from_secs(5);

    let previous = rtc.last_update;

    rtc.update();

    assert_eq!(
        total_seconds(&rtc.current),
        10 + (rtc.last_update - previous).as_secs()
    );
}

#[test]
fn test_rtc_seconds_to_minutes() {
    let mut rtc = RTCStr::default();

    rtc.current.seconds = 59;
    rtc.last_update = now() - Duration::from_secs(1);

    let previous = rtc.last_update;

    rtc.update();

    assert_eq!(
        total_seconds(&rtc.current),
        59 + (rtc.last_update - previous).as_secs()
    );

    assert!(rtc.current.seconds < 60);
}

#[test]
fn test_rtc_minutes_to_hours() {
    let mut rtc = RTCStr::default();

    rtc.current.minutes = 59;
    rtc.current.seconds = 59;

    rtc.last_update = now() - Duration::from_secs(1);

    let previous = rtc.last_update;

    rtc.update();

    assert_eq!(
        total_seconds(&rtc.current),
        3599 + (rtc.last_update - previous).as_secs()
    );

    assert!(rtc.current.minutes < 60);
}

#[test]
fn test_rtc_hours_to_days() {
    let mut rtc = RTCStr::default();

    rtc.current.hours = 23;
    rtc.current.minutes = 59;
    rtc.current.seconds = 59;

    rtc.last_update = now() - Duration::from_secs(1);

    let previous = rtc.last_update;

    rtc.update();

    assert_eq!(
        total_seconds(&rtc.current),
        86399 + (rtc.last_update - previous).as_secs()
    );

    assert!(rtc.current.hours < 24);
}

#[test]
fn test_rtc_day_counter_overflow() {
    let mut rtc = RTCStr::default();

    rtc.current.days = 511;
    rtc.current.hours = 23;
    rtc.current.minutes = 59;
    rtc.current.seconds = 59;

    rtc.last_update = now() - Duration::from_secs(1);

    let previous = rtc.last_update;

    rtc.update();

    let expected = (44236799 + (rtc.last_update - previous).as_secs()) % 44236800;

    assert_eq!(total_seconds(&rtc.current), expected);

    assert!(rtc.current.carry);
    assert!(rtc.current.days <= 511);
}

#[test]
fn test_rtc_carry_is_sticky() {
    let mut rtc = RTCStr::default();

    rtc.current.carry = true;
    rtc.last_update = now() - Duration::from_secs(10);

    rtc.update();

    assert!(rtc.current.carry);

    rtc.write(0x0C, 0x40);

    assert!(!rtc.current.carry);
}

#[test]
fn test_rtc_multiple_day_counter_overflows() {
    let mut rtc = RTCStr::default();

    rtc.current.days = 10;

    rtc.last_update = now() - Duration::from_secs(1024 * 86400 + 3661);

    let previous = rtc.last_update;

    rtc.update();

    let expected = (10 * 86400 + (rtc.last_update - previous).as_secs()) % 44236800;

    assert_eq!(total_seconds(&rtc.current), expected);

    assert!(rtc.current.carry);
    assert!(rtc.current.days <= 511);
}

#[test]
fn test_rtc_halt_and_resume() {
    let mut rtc = halted_rtc();

    rtc.current.seconds = 20;
    rtc.last_update = now() - Duration::from_secs(86400);

    rtc.update();

    assert_eq!(total_seconds(&rtc.current), 20);

    // Resume without accumulating halted time.
    rtc.write(0x0C, 0x00);

    assert!(!rtc.current.halt);
    assert_eq!(total_seconds(&rtc.current), 20);

    // Simulate five seconds while running.
    rtc.subseconds = Duration::ZERO;
    rtc.last_update = now() - Duration::from_secs(5);

    let previous = rtc.last_update;

    rtc.update();

    assert_eq!(
        total_seconds(&rtc.current),
        20 + (rtc.last_update - previous).as_secs()
    );
}

// RTC registers

#[test]
fn test_rtc_seconds_register_mask() {
    let mut rtc = halted_rtc();

    for byte in 0u8..=255 {
        rtc.write(0x08, byte);
        latch(&mut rtc);

        assert_eq!(rtc.current.seconds, byte & 0x3F);

        assert_eq!(rtc.read(0x08), byte & 0x3F);
    }
}

#[test]
fn test_rtc_minutes_register_mask() {
    let mut rtc = halted_rtc();

    for byte in 0u8..=255 {
        rtc.write(0x09, byte);
        latch(&mut rtc);

        assert_eq!(rtc.current.minutes, byte & 0x3F);

        assert_eq!(rtc.read(0x09), byte & 0x3F);
    }
}

#[test]
fn test_rtc_hours_register_mask() {
    let mut rtc = halted_rtc();

    for byte in 0u8..=255 {
        rtc.write(0x0A, byte);
        latch(&mut rtc);

        assert_eq!(rtc.current.hours, byte & 0x1F);

        assert_eq!(rtc.read(0x0A), byte & 0x1F);
    }
}

#[test]
fn test_rtc_day_low_preserves_day_high() {
    let mut rtc = halted_rtc();

    for high in [0u16, 0x0100] {
        rtc.current.days = high | 0x00FF;

        for byte in 0u8..=255 {
            rtc.write(0x0B, byte);
            latch(&mut rtc);

            assert_eq!(rtc.current.days, high | byte as u16);

            assert_eq!(rtc.read(0x0B), byte);

            assert_eq!(rtc.read(0x0C) & 0x01, (high >> 8) as u8);
        }
    }
}

#[test]
fn test_rtc_day_high_and_flags() {
    let mut rtc = halted_rtc();

    for byte in 0u8..=255 {
        rtc.current.halt = true;
        rtc.current.days = 0x00AB;

        rtc.write(0x0C, byte);

        assert_eq!(rtc.current.days, 0x00AB | (((byte & 0x01) as u16) << 8));

        assert_eq!(rtc.current.halt, byte & 0x40 != 0);

        assert_eq!(rtc.current.carry, byte & 0x80 != 0);

        // Copy directly to avoid elapsed time
        // when testing unhalted values.
        rtc.latched = rtc.current;

        assert_eq!(rtc.read(0x0C), byte & 0xC1);

        assert!(rtc.current.days <= 511);
    }
}

// Latching

#[test]
fn test_rtc_latch_sequence() {
    let mut rtc = halted_rtc();

    rtc.write(0x08, 42);

    assert_eq!(rtc.read(0x08), 0);

    rtc.latch(0x00);

    assert_eq!(rtc.read(0x08), 0);

    rtc.latch(0x01);

    assert_eq!(rtc.read(0x08), 42);
}

#[test]
fn test_rtc_invalid_latch_sequences() {
    let mut rtc = halted_rtc();

    rtc.write(0x08, 42);

    for byte in [0x01, 0x01, 0x00, 0x02, 0x01, 0xFF, 0x01] {
        rtc.latch(byte);

        assert_eq!(rtc.read(0x08), 0);
    }

    latch(&mut rtc);

    assert_eq!(rtc.read(0x08), 42);
}

#[test]
fn test_rtc_latched_registers_remain_frozen() {
    let mut rtc = halted_rtc();

    rtc.write(0x08, 10);
    latch(&mut rtc);

    rtc.write(0x08, 20);

    assert_eq!(rtc.current.seconds, 20);
    assert_eq!(rtc.read(0x08), 10);

    rtc.latch(0x01);

    assert_eq!(rtc.read(0x08), 10);

    latch(&mut rtc);

    assert_eq!(rtc.read(0x08), 20);
}

#[test]
fn test_rtc_latch_copies_all_registers() {
    let mut rtc = halted_rtc();

    rtc.write(0x08, 42);
    rtc.write(0x09, 35);
    rtc.write(0x0A, 21);
    rtc.write(0x0B, 0xAB);
    rtc.write(0x0C, 0xC1);

    latch(&mut rtc);

    assert_registers_equal(&rtc.current, &rtc.latched);

    assert_eq!(rtc.read(0x08), 42);
    assert_eq!(rtc.read(0x09), 35);
    assert_eq!(rtc.read(0x0A), 21);
    assert_eq!(rtc.read(0x0B), 0xAB);
    assert_eq!(rtc.read(0x0C), 0xC1);
}

// Persistence

#[test]
fn test_rtc_save_binary_format() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.rtc");

    let mut rtc = halted_rtc();

    rtc.current.seconds = 42;
    rtc.current.minutes = 35;
    rtc.current.hours = 21;
    rtc.current.days = 0x01AB;
    rtc.current.carry = true;

    rtc.save(path.to_str().unwrap()).unwrap();

    let data = std::fs::read(&path).unwrap();

    assert_eq!(data.len(), 21);

    assert_eq!(&data[..5], &[42, 35, 21, 0xAB, 0xC1]);

    let timestamp = Duration::new(
        u64::from_le_bytes(data[5..13].try_into().unwrap()),
        u32::from_le_bytes(data[13..17].try_into().unwrap()),
    );
    let subseconds = u32::from_le_bytes(data[17..21].try_into().unwrap());

    assert_eq!(timestamp, rtc.last_update);
    assert_eq!(subseconds, rtc.subseconds.subsec_nanos());
}

#[test]
fn test_rtc_save_load_roundtrip() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.rtc");

    let mut original = halted_rtc();

    original.current.seconds = 58;
    original.current.minutes = 42;
    original.current.hours = 15;
    original.current.days = 511;
    original.current.carry = true;

    original.save(path.to_str().unwrap()).unwrap();

    let mut restored = RTCStr::default();

    restored.load(path.to_str().unwrap()).unwrap();

    assert_registers_equal(&original.current, &restored.current);

    assert_registers_equal(&restored.current, &restored.latched);

    assert_eq!(restored.latch_val, 0xFF);
}

#[test]
fn test_rtc_load_accumulates_elapsed_time() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.rtc");

    let timestamp = now() - Duration::from_secs(3661);

    let mut data = [0u8; 21];

    data[0] = 10;
    data[5..13].copy_from_slice(&timestamp.as_secs().to_le_bytes());
    data[13..17].copy_from_slice(&timestamp.subsec_nanos().to_le_bytes());

    std::fs::write(&path, data).unwrap();

    let mut rtc = RTCStr::default();

    rtc.load(path.to_str().unwrap()).unwrap();

    let expected = 10 + (rtc.last_update - timestamp).as_secs();

    assert_eq!(total_seconds(&rtc.current), expected);

    assert_registers_equal(&rtc.current, &rtc.latched);
}

#[test]
fn test_rtc_load_halted_clock() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.rtc");

    let mut data = [0u8; 21];

    data[0] = 42;
    data[1] = 35;
    data[2] = 12;
    data[3] = 0xAB;
    data[4] = 0xC1;

    let timestamp = now() - Duration::from_secs(86400);
    data[5..13].copy_from_slice(&timestamp.as_secs().to_le_bytes());
    data[13..17].copy_from_slice(&timestamp.subsec_nanos().to_le_bytes());

    std::fs::write(&path, data).unwrap();

    let mut rtc = RTCStr::default();

    rtc.load(path.to_str().unwrap()).unwrap();

    assert_eq!(rtc.current.seconds, 42);
    assert_eq!(rtc.current.minutes, 35);
    assert_eq!(rtc.current.hours, 12);
    assert_eq!(rtc.current.days, 0x01AB);

    assert!(rtc.current.halt);
    assert!(rtc.current.carry);
}

#[test]
fn test_rtc_reject_invalid_file_size() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.rtc");

    let mut rtc = halted_rtc();

    rtc.current.seconds = 42;

    latch(&mut rtc);

    let original = rtc.current;
    let original_latched = rtc.latched;
    let original_timestamp = rtc.last_update;
    let original_latch = rtc.latch_val;

    for size in [0, 5, 12, 13, 14, 20, 22, 32, 512] {
        std::fs::write(&path, vec![0; size]).unwrap();

        assert_eq!(
            rtc.load(path.to_str().unwrap()).unwrap_err().kind(),
            ErrorKind::InvalidData
        );

        assert_registers_equal(&rtc.current, &original);

        assert_registers_equal(&rtc.latched, &original_latched);

        assert_eq!(rtc.last_update, original_timestamp);

        assert_eq!(rtc.latch_val, original_latch);
    }
}

#[test]
fn test_rtc_reject_invalid_register_values() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("game.rtc");

    let mut rtc = halted_rtc();

    rtc.current.seconds = 42;

    let original = rtc.current;

    for (offset, value) in [
        (0, 0x40),
        (0, 0xFF),
        (1, 0x40),
        (1, 0xFF),
        (2, 0x20),
        (2, 0xFF),
        (4, 0x02),
        (4, 0x20),
        (4, 0xFF),
    ] {
        let mut data = [0u8; 21];

        data[offset] = value;

        std::fs::write(&path, data).unwrap();

        assert_eq!(
            rtc.load(path.to_str().unwrap()).unwrap_err().kind(),
            ErrorKind::InvalidData
        );

        assert_registers_equal(&rtc.current, &original);
    }
}

#[test]
fn test_rtc_persistence_io_errors() {
    let dir = tempdir().unwrap();

    let missing = dir.path().join("missing.rtc");

    let invalid = dir.path().join("missing_directory").join("game.rtc");

    let mut rtc = RTCStr::default();

    assert_eq!(
        rtc.load(missing.to_str().unwrap()).unwrap_err().kind(),
        ErrorKind::NotFound
    );

    assert!(rtc.save(invalid.to_str().unwrap()).is_err());
}
