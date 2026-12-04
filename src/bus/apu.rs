use crate::bus::PostBootDmg;

const READ_MASKS: [u8; 0x16] = [
    // Channel 1
    0x80, // FF10 - NR10
    0x3F, // FF11 - NR11
    0x00, // FF12 - NR12
    0xFF, // FF13 - NR13
    0xBF, // FF14 - NR14
    0xFF, // FF15 - Unused
    // Channel 2
    0x3F, // FF16 - NR21
    0x00, // FF17 - NR22
    0xFF, // FF18 - NR23
    0xBF, // FF19 - NR24
    // Channel 3
    0x7F, // FF1A - NR30
    0xFF, // FF1B - NR31
    0x9F, // FF1C - NR32
    0xFF, // FF1D - NR33
    0xBF, // FF1E - NR34
    0xFF, // FF1F - Unused
    // Channel 4
    0xFF, // FF20 - NR41
    0x00, // FF21 - NR42
    0x00, // FF22 - NR43
    0xBF, // FF23 - NR44
    // Global control
    0x00, // FF24 - NR50
    0x00, // FF25 - NR51
];

const WRITE_MASKS: [u8; 0x16] = [
    // Channel 1
    0x7F, // FF10 - NR10
    0xFF, // FF11 - NR11
    0xFF, // FF12 - NR12
    0xFF, // FF13 - NR13
    0xC7, // FF14 - NR14
    0x00, // FF15 - Unused
    // Channel 2
    0xFF, // FF16 - NR21
    0xFF, // FF17 - NR22
    0xFF, // FF18 - NR23
    0xC7, // FF19 - NR24
    // Channel 3
    0x80, // FF1A - NR30
    0xFF, // FF1B - NR31
    0x60, // FF1C - NR32
    0xFF, // FF1D - NR33
    0xC7, // FF1E - NR34
    0x00, // FF1F - Unused
    // Channel 4
    0x3F, // FF20 - NR41
    0xFF, // FF21 - NR42
    0xFF, // FF22 - NR43
    0xC0, // FF23 - NR44
    // Global control
    0xFF, // FF24 - NR50
    0xFF, // FF25 - NR51
];

pub const SAMPLE_RATE: u32 = 48_000;
const CLOCK: u32 = 4_194_304;
const BUFFER_LIMIT: usize = 8192; // Interleaved stereo samples.
const DUTY: [[u8; 8]; 4] = [
    [0, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 0, 0, 1],
    [1, 0, 0, 0, 0, 1, 1, 1],
    [0, 1, 1, 1, 1, 1, 1, 0],
];
const LENGTH_REG: [usize; 4] = [1, 6, 11, 16];
const CONTROL_REG: [usize; 4] = [4, 9, 14, 19];
const ENVELOPE_REG: [usize; 4] = [2, 7, 0, 17];

#[derive(Debug, Default)]
struct Channel {
    length: u16,
    timer: u32,
    position: u8,
    volume: u8,
    envelope_timer: u8,
    envelope_running: bool,
}

#[derive(Debug, Default)]
pub struct AudioProccesingUnit {
    registers: [u8; 0x16],
    wave_ram: [u8; 0x10],
    enabled: bool,
    channel_enable: [bool; 4],
    frame_step: u8,
    frame_cycles: u16,
    channels: [Channel; 4],
    sweep_shadow: u16,
    sweep_timer: u8,
    sweep_enabled: bool,
    sweep_negated: bool,
    lfsr: u16,
    sample_phase: u32,
    samples: Vec<f32>,
    capacitor: [f32; 2],
    wave_access_cycles: u8,
}

impl PostBootDmg for AudioProccesingUnit {
    fn post() -> Self {
        let mut apu = Self::default();

        apu.power_on();

        apu.registers[0] = 0x00;
        apu.registers[1] = 0x80;
        apu.registers[2] = 0xF3;
        apu.registers[3] = 0xC1;
        apu.registers[4] = 0x07;

        apu.registers[20] = 0x77;
        apu.registers[21] = 0xF3;

        apu.trigger(0);
        apu.channels[0].volume = 0;
        apu.channels[0].envelope_running = false;

        apu
    }
}

impl AudioProccesingUnit {
    pub fn read_byte(&self, addr: u16) -> Option<u8> {
        match addr {
            0xFF10..=0xFF25 => {
                let index = (addr - 0xFF10) as usize;
                Some(self.registers[index] | READ_MASKS[index])
            }
            0xFF26 => Some(
                (self.enabled as u8) << 7
                    | 0x70
                    | (self.channel_enable[3] as u8) << 3
                    | (self.channel_enable[2] as u8) << 2
                    | (self.channel_enable[1] as u8) << 1
                    | (self.channel_enable[0] as u8),
            ),
            0xFF27..=0xFF2F => Some(0xFF),
            0xFF30..=0xFF3F => Some(
                self.wave_ram_index(addr)
                    .map_or(0xFF, |index| self.wave_ram[index]),
            ),
            _ => None,
        }
    }

    pub fn write_byte(&mut self, addr: u16, byte: u8) -> Option<()> {
        match addr {
            0xFF10..=0xFF25 => {
                let index = (addr - 0xFF10) as usize;
                if self.enabled {
                    let old = self.registers[index];
                    self.registers[index] = byte & WRITE_MASKS[index];
                    self.register_written(index, old, byte);
                } else {
                    match addr {
                        0xFF11 | 0xFF16 | 0xFF20 => {
                            self.registers[index] = byte & 0x3F;
                        }
                        0xFF1B => {
                            self.registers[index] = byte;
                        }
                        _ => (),
                    }
                }
                if let Some(ch) = LENGTH_REG.iter().position(|&reg| reg == index) {
                    self.channels[ch].length = if ch == 2 {
                        256 - byte as u16
                    } else {
                        64 - (byte & 0x3F) as u16
                    };
                }
                Some(())
            }
            0xFF26 => {
                match (self.enabled, byte & 0x80 != 0) {
                    (false, true) => self.power_on(),
                    (true, false) => self.power_off(),
                    _ => (),
                }
                Some(())
            }
            0xFF27..=0xFF2F => Some(()),
            0xFF30..=0xFF3F => {
                if let Some(index) = self.wave_ram_index(addr) {
                    self.wave_ram[index] = byte;
                }
                Some(())
            }
            _ => None,
        }
    }

    fn power_on(&mut self) {
        self.enabled = true;
        self.frame_step = 0;
        self.frame_cycles = 0;
    }

    fn power_off(&mut self) {
        self.wave_access_cycles = 0;
        self.enabled = false;
        self.registers.fill(0);
        self.channel_enable.fill(false);
        self.frame_step = 0;
        self.frame_cycles = 0;
        // DMG retains the internal length counters, not the register contents.
        for channel in &mut self.channels {
            let length = channel.length;
            *channel = Channel {
                length,
                ..Channel::default()
            };
        }
        self.sweep_shadow = 0;
        self.sweep_timer = 0;
        self.sweep_enabled = false;
        self.sweep_negated = false;
        self.lfsr = 0;
        self.capacitor = [0.0; 2];
    }

    fn dac_enabled(&self, ch: usize) -> bool {
        if ch == 2 {
            self.registers[10] & 0x80 != 0
        } else {
            self.registers[ENVELOPE_REG[ch]] & 0xF8 != 0
        }
    }

    fn frequency(&self, ch: usize) -> u16 {
        let hi = CONTROL_REG[ch];
        ((self.registers[hi] as u16 & 7) << 8) | self.registers[hi - 1] as u16
    }

    fn period(&self, ch: usize) -> u32 {
        if ch == 3 {
            let nr43 = self.registers[18];
            let divisor = [8u32, 16, 32, 48, 64, 80, 96, 112][(nr43 & 7) as usize];
            divisor << (nr43 >> 4)
        } else {
            (2048 - self.frequency(ch) as u32) * if ch == 2 { 2 } else { 4 }
        }
    }

    fn register_written(&mut self, index: usize, old: u8, byte: u8) {
        if index == 0 && self.sweep_negated && old & 8 != 0 && byte & 8 == 0 {
            self.channel_enable[0] = false;
        }
        for ch in 0..4 {
            let dac_reg = if ch == 2 { 10 } else { ENVELOPE_REG[ch] };
            if index == dac_reg && !self.dac_enabled(ch) {
                self.channel_enable[ch] = false;
            }
        }
        if let Some(ch) = CONTROL_REG.iter().position(|&reg| reg == index) {
            let length_enabled = byte & 0x40 != 0;
            let extra_clock = self.frame_step & 1 != 0;
            if length_enabled && old & 0x40 == 0 && extra_clock {
                self.decrement_length(ch);
            }
            if byte & 0x80 != 0 {
                let reload = self.channels[ch].length == 0;
                self.trigger(ch);
                if length_enabled && extra_clock && reload {
                    self.decrement_length(ch);
                }
            }
        }
    }

    fn trigger(&mut self, ch: usize) {
        if ch == 2 {
            self.corrupt_wave_ram();
        }
        self.channel_enable[ch] = self.dac_enabled(ch);
        let period = self.period(ch);
        let envelope = self.registers[ENVELOPE_REG[ch]];
        let channel = &mut self.channels[ch];
        if channel.length == 0 {
            channel.length = if ch == 2 { 256 } else { 64 };
        }
        channel.timer = period;
        if ch == 2 {
            channel.position = 0;
            channel.timer += 6;
            self.wave_access_cycles = 0;
        }
        if ch != 2 {
            channel.volume = envelope >> 4;
            channel.envelope_timer = Self::pace(envelope & 7);
            channel.envelope_running = true;
        }
        if ch == 3 {
            self.lfsr = 0x7FFF;
        }
        if ch == 0 {
            let nr10 = self.registers[0];
            self.sweep_shadow = self.frequency(0);
            self.sweep_timer = Self::pace((nr10 >> 4) & 7);
            self.sweep_enabled = nr10 & 0x77 != 0;
            self.sweep_negated = false;
            if nr10 & 7 != 0 {
                self.sweep_calculate();
            }
        }
    }

    fn pace(value: u8) -> u8 {
        if value == 0 { 8 } else { value }
    }

    fn decrement_length(&mut self, ch: usize) {
        if self.channels[ch].length > 0 {
            self.channels[ch].length -= 1;
            if self.channels[ch].length == 0 {
                self.channel_enable[ch] = false;
            }
        }
    }

    fn clock_length(&mut self) {
        for ch in 0..4 {
            if self.registers[CONTROL_REG[ch]] & 0x40 != 0 {
                self.decrement_length(ch);
            }
        }
    }

    fn sweep_calculate(&mut self) -> Option<u16> {
        let nr10 = self.registers[0];
        let delta = self.sweep_shadow >> (nr10 & 7);
        let result = if nr10 & 8 != 0 {
            self.sweep_negated = true;
            self.sweep_shadow - delta
        } else {
            self.sweep_shadow + delta
        };
        if result > 2047 {
            self.channel_enable[0] = false;
            None
        } else {
            Some(result)
        }
    }

    fn clock_sweep(&mut self) {
        if self.sweep_timer > 0 {
            self.sweep_timer -= 1;
        }

        if self.sweep_timer != 0 {
            return;
        }

        let nr10 = self.registers[0];
        let pace = (nr10 >> 4) & 7;
        let shift = nr10 & 7;

        self.sweep_timer = Self::pace(pace);

        if !self.sweep_enabled || pace == 0 {
            return;
        }

        if let Some(next) = self.sweep_calculate() {
            if shift != 0 {
                self.sweep_shadow = next;
                self.registers[3] = next as u8;
                self.registers[4] = (self.registers[4] & !7) | (next >> 8) as u8;

                self.sweep_calculate();
            }
        }
    }

    fn clock_envelope(&mut self) {
        for ch in [0, 1, 3] {
            let reg = self.registers[ENVELOPE_REG[ch]];
            let channel = &mut self.channels[ch];
            if !channel.envelope_running {
                continue;
            }
            if channel.envelope_timer > 0 {
                channel.envelope_timer -= 1;
            }
            if channel.envelope_timer != 0 {
                continue;
            }
            channel.envelope_timer = Self::pace(reg & 7);
            if reg & 7 == 0 {
                continue;
            }
            if reg & 8 != 0 && channel.volume < 15 {
                channel.volume += 1;
            } else if reg & 8 == 0 && channel.volume > 0 {
                channel.volume -= 1;
            } else {
                channel.envelope_running = false;
            }
        }
    }

    fn clock_frame_sequencer(&mut self) {
        if !self.enabled {
            return;
        }
        match self.frame_step {
            0 | 4 => self.clock_length(),
            2 | 6 => {
                self.clock_length();
                self.clock_sweep();
            }
            7 => self.clock_envelope(),
            _ => (),
        }
        self.frame_step = (self.frame_step + 1) & 7;
    }

    fn advance_channels(&mut self, cycles: u32) {
        self.wave_access_cycles = self
            .wave_access_cycles
            .saturating_sub(cycles.min(255) as u8);

        for ch in 0..4 {
            if !self.channel_enable[ch] {
                continue;
            }

            if ch == 3 && self.registers[18] >> 4 >= 14 {
                continue;
            }

            let period = self.period(ch);
            let channel = &mut self.channels[ch];
            let mut remaining = cycles;

            if channel.timer == 0 {
                channel.timer = period;
            }

            while remaining >= channel.timer {
                remaining -= channel.timer;
                channel.timer = period;

                match ch {
                    0 | 1 => {
                        channel.position = (channel.position + 1) & 7;
                    }

                    2 => {
                        channel.position = (channel.position + 1) & 31;

                        self.wave_access_cycles = 2u8.saturating_sub(remaining.min(255) as u8);
                    }

                    _ => {
                        let feedback = (self.lfsr ^ (self.lfsr >> 1)) & 1;

                        self.lfsr = (self.lfsr >> 1) | (feedback << 14);

                        if self.registers[18] & 8 != 0 {
                            self.lfsr = (self.lfsr & !(1 << 6)) | (feedback << 6);
                        }
                    }
                }
            }

            channel.timer -= remaining;
        }
    }

    fn digital_sample(&self, ch: usize) -> u8 {
        if !self.channel_enable[ch] {
            return 0;
        }
        let channel = &self.channels[ch];
        match ch {
            0 | 1 => {
                DUTY[(self.registers[LENGTH_REG[ch]] >> 6) as usize][channel.position as usize]
                    * channel.volume
            }
            2 => {
                let byte = self.wave_ram[(channel.position / 2) as usize];
                let nibble = if channel.position & 1 == 0 {
                    byte >> 4
                } else {
                    byte & 15
                };
                match (self.registers[12] >> 5) & 3 {
                    0 => 0,
                    1 => nibble,
                    2 => nibble >> 1,
                    _ => nibble >> 2,
                }
            }
            _ => {
                if self.lfsr & 1 == 0 {
                    channel.volume
                } else {
                    0
                }
            }
        }
    }

    fn mix(&mut self) -> [f32; 2] {
        if !self.enabled || !(0..4).any(|ch| self.dac_enabled(ch)) {
            return [0.0; 2];
        }
        let mut output = [0.0; 2];
        let routing = self.registers[21];
        let volume = self.registers[20];
        for ch in 0..4 {
            if !self.dac_enabled(ch) {
                continue;
            }
            let sample = 1.0 - self.digital_sample(ch) as f32 * (2.0 / 15.0);
            if routing & (1 << (ch + 4)) != 0 {
                output[0] += sample;
            }
            if routing & (1 << ch) != 0 {
                output[1] += sample;
            }
        }
        output[0] *= (((volume >> 4) & 7) + 1) as f32 / 32.0;
        output[1] *= ((volume & 7) + 1) as f32 / 32.0;
        for side in 0..2 {
            let input = output[side];
            output[side] = input - self.capacitor[side];
            self.capacitor[side] = input - output[side] * 0.99634;
            output[side] = output[side].clamp(-1.0, 1.0);
        }
        output
    }

    pub fn tick(&mut self, cycles: u16) {
        // Advance in chunks ending at the next sample or sequencer event.
        let mut remaining = cycles as u32;
        while remaining != 0 {
            let sample_in = (CLOCK - self.sample_phase).div_ceil(SAMPLE_RATE);
            let frame_in = if self.enabled {
                8192 - self.frame_cycles as u32
            } else {
                u32::MAX
            };
            let step = remaining.min(sample_in).min(frame_in);
            if self.enabled {
                self.advance_channels(step);
                self.frame_cycles += step as u16;
                if self.frame_cycles == 8192 {
                    self.frame_cycles = 0;
                    self.clock_frame_sequencer();
                }
            }
            self.sample_phase += step * SAMPLE_RATE;
            if self.sample_phase >= CLOCK {
                self.sample_phase -= CLOCK;
                let sample = self.mix();
                if self.samples.len() < BUFFER_LIMIT {
                    self.samples.extend_from_slice(&sample);
                }
            }
            remaining -= step;
        }
    }

    pub fn take_samples(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.samples)
    }

    fn wave_ram_index(&self, addr: u16) -> Option<usize> {
        if !self.channel_enable[2] {
            Some((addr - 0xFF30) as usize)
        } else if self.wave_access_cycles != 0 {
            Some((self.channels[2].position / 2) as usize)
        } else {
            None
        }
    }

    fn corrupt_wave_ram(&mut self) {
        if !self.channel_enable[2] {
            return;
        }

        if self.channels[2].timer != 2 {
            return;
        }

        let position = (self.channels[2].position + 1) & 31;
        let index = (position / 2) as usize;

        if index < 4 {
            self.wave_ram[0] = self.wave_ram[index];
        } else {
            let start = index & !3;
            self.wave_ram.copy_within(start..start + 4, 0);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/bus/apu.rs"]
mod apu;
