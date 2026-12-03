//! Host playback is deliberately separate from emulated audio timing.
use rodio::{OutputStream, Sink, Source};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::Duration,
};

const SAMPLE_RATE: u32 = 48_000;
const CLOCK_HZ: u64 = 4_194_304;
const MAX_FRAMES: usize = 5_760; // 120 ms of software buffering.
const START_FRAMES: usize = 1_920; // 40 ms of pre-roll.

#[derive(Default)]
struct PlaybackQueue {
    frames: VecDeque<[f32; 2]>,
    primed: bool,
}

impl PlaybackQueue {
    fn cycle_budget(&self) -> u64 {
        // Leave room for sample phase rounding and the last CPU instruction.
        let free = MAX_FRAMES
            .saturating_sub(self.frames.len())
            .saturating_sub(4);
        free as u64 * CLOCK_HZ / u64::from(SAMPLE_RATE)
    }

    fn next_frame(&mut self) -> [f32; 2] {
        if !self.primed {
            if self.frames.len() < START_FRAMES {
                return [0.0; 2];
            }
            self.primed = true;
        }
        if let Some(frame) = self.frames.pop_front() {
            frame
        } else {
            // Rebuffer after an underrun, rather than repeatedly playing tiny bursts.
            self.primed = false;
            [0.0; 2]
        }
    }

    fn clear(&mut self) {
        self.frames.clear();
        self.primed = false;
    }
}

struct PlaybackSource {
    queue: Arc<Mutex<PlaybackQueue>>,
    right: Option<f32>,
}

impl Iterator for PlaybackSource {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(right) = self.right.take() {
            return Some(right);
        }
        let [left, right] = self.queue.lock().unwrap().next_frame();
        self.right = Some(right);
        Some(left)
    }
}

impl Source for PlaybackSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub(super) struct AudioOutput {
    queue: Arc<Mutex<PlaybackQueue>>,
    _sink: Sink,
    _stream: OutputStream,
}

impl AudioOutput {
    pub(super) fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let (stream, handle) = OutputStream::try_default()?;
        let sink = Sink::try_new(&handle)?;
        sink.set_volume(0.35);
        let queue = Arc::new(Mutex::new(PlaybackQueue::default()));
        sink.append(PlaybackSource {
            queue: Arc::clone(&queue),
            right: None,
        });
        Ok(Self {
            queue,
            _sink: sink,
            _stream: stream,
        })
    }

    pub(super) fn cycle_budget(&self) -> u64 {
        self.queue.lock().unwrap().cycle_budget()
    }

    pub(super) fn submit(&mut self, samples: Vec<f32>) {
        // The producer is throttled before emulation, not after producing samples.
        // Never discard a batch merely because the playback queue is busy.
        debug_assert_eq!(samples.len() % 2, 0);
        let mut queue = self.queue.lock().unwrap();
        queue
            .frames
            .extend(samples.chunks_exact(2).map(|s| [s[0], s[1]]));
    }

    pub(super) fn clear(&mut self) {
        self.queue.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_preroll_preserves_samples() {
        let mut q = PlaybackQueue::default();
        q.frames.push_back([0.25, -0.5]);
        assert_eq!(q.next_frame(), [0.0; 2]);
        assert_eq!(q.frames.len(), 1);
        q.frames
            .extend(std::iter::repeat_n([0.5, 0.75], START_FRAMES - 1));
        assert_eq!(q.next_frame(), [0.25, -0.5]);
        assert_eq!(q.next_frame(), [0.5, 0.75]);
    }

    #[test]
    fn audio_backpressure_counts_frames_not_batches() {
        let mut q = PlaybackQueue::default();
        assert!(q.cycle_budget() > CLOCK_HZ / 10);
        q.frames.resize(MAX_FRAMES, [0.0; 2]);
        assert_eq!(q.cycle_budget(), 0);
        for _ in 0..480 {
            q.next_frame();
        }
        let budget = q.cycle_budget();
        assert!(budget > 0);
        assert!(budget * u64::from(SAMPLE_RATE) / CLOCK_HZ <= 476);
    }

    #[test]
    fn audio_underrun_rebuffers_without_discarding() {
        let mut q = PlaybackQueue::default();
        q.frames.resize(START_FRAMES, [0.25, 0.5]);
        for _ in 0..START_FRAMES {
            assert_eq!(q.next_frame(), [0.25, 0.5]);
        }
        assert_eq!(q.next_frame(), [0.0; 2]);
        q.frames.push_back([0.75, -0.25]);
        assert_eq!(q.next_frame(), [0.0; 2]);
        assert_eq!(q.frames.len(), 1);
    }

    #[test]
    fn audio_clear_resets_preroll() {
        let mut q = PlaybackQueue::default();
        q.frames.resize(START_FRAMES, [1.0; 2]);
        q.next_frame();
        q.clear();
        assert!(q.frames.is_empty());
        assert!(!q.primed);
        assert_eq!(q.next_frame(), [0.0; 2]);
    }

    #[test]
    fn audio_source_keeps_stereo_order() {
        let queue = Arc::new(Mutex::new(PlaybackQueue::default()));
        queue
            .lock()
            .unwrap()
            .frames
            .resize(START_FRAMES, [0.25, -0.5]);
        let mut source = PlaybackSource { queue, right: None };
        assert_eq!(source.next(), Some(0.25));
        assert_eq!(source.next(), Some(-0.5));
        assert_eq!(source.next(), Some(0.25));
        assert_eq!(source.next(), Some(-0.5));
    }
}
