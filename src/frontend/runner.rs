//! Host execution policy, separate from the GPUI view and emulated hardware.
use super::{
    audio::AudioOutput,
    controller::{CLOCK_HZ, Controller, cycle_budget},
};
use std::time::{Duration, Instant};

pub(super) struct Runner {
    pub core: Controller,
    audio: Option<AudioOutput>,
    last: Instant,
    credit: f64,
    sample: (Instant, u64, u64),
    pub fps: f64,
    pub speed: f64,
}

impl Runner {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            core: Controller::default(),
            audio: AudioOutput::new().ok(),
            last: now,
            credit: 0.0,
            sample: (now, 0, 0),
            fps: 0.0,
            speed: 0.0,
        }
    }

    pub fn reset_clock(&mut self) {
        self.last = Instant::now();
        self.credit = 0.0;
        self.sample = (self.last, self.core.cycles, self.core.frames);
        self.fps = 0.0;
        self.speed = 0.0;
        let _ = self.core.cpu.frontend_take_audio();
        if let Some(audio) = &mut self.audio {
            audio.clear();
        }
    }

    // Pace CPU cycles against the monotonic host clock, independently of audio.
    pub fn poll(&mut self) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last).as_secs_f64().min(0.05);
        self.last = now;
        if self.core.running {
            self.credit = (self.credit + cycle_budget(elapsed, self.core.speed))
                .min(cycle_budget(0.05, self.core.speed));
            let budget = self.credit.max(0.0) as u64;
            self.credit -= self.core.run_budget_timed(budget, Duration::from_millis(2)) as f64;
        }
        if !self.core.running || self.core.cpu.frontend_status().2 {
            self.credit = 0.0;
        }
        let samples = self.core.cpu.frontend_take_audio();
        if let Some(audio) = &mut self.audio {
            if self.core.running && self.core.speed == 1.0 && !self.core.cpu.frontend_status().2 {
                audio.submit(samples);
            } else {
                audio.clear();
            }
        }
        let dt = now.duration_since(self.sample.0).as_secs_f64();
        let interval = if self.core.speed <= 0.01 { 5.0 } else { 1.0 };
        if dt >= interval {
            self.fps = self.core.frames.saturating_sub(self.sample.2) as f64 / dt;
            self.speed = self.core.cycles.saturating_sub(self.sample.1) as f64 / dt / CLOCK_HZ;
            self.sample = (now, self.core.cycles, self.core.frames);
        }
    }
}

// One timer drives the session, regardless of which native windows are open.
// Rendering is coalesced separately, so a detached display cannot double-step the CPU.
pub(super) fn start(session: super::app::Shared, cx: &gpui::App) {
    cx.spawn(async move |cx| {
        let mut last_draw = Instant::now();
        let mut period = Duration::from_millis(1);
        let mut next_poll = Instant::now() + period;
        loop {
            cx.background_executor()
                .timer(
                    next_poll
                        .saturating_duration_since(Instant::now())
                        .max(Duration::from_micros(100)),
                )
                .await;
            let woke = Instant::now();
            let keep_running = cx.update(|app| {
                let mut s = session.borrow_mut();
                if s.closed {
                    return false;
                }
                let was_running = s.runner.core.running;
                s.runner.poll();
                let changed = was_running != s.runner.core.running;
                period = Duration::from_millis(if s.runner.core.running { 1 } else { 20 });
                let redraw = changed
                    || ((was_running || s.joypad)
                        && last_draw.elapsed() >= Duration::from_millis(16));
                drop(s);
                if redraw {
                    last_draw = Instant::now();
                    app.refresh_windows();
                }
                true
            });
            if !matches!(keep_running, Ok(true)) {
                break;
            }
            next_poll = woke + period;
        }
    })
    .detach();
}
