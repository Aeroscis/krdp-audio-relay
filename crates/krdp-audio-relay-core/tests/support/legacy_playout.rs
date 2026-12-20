#[derive(Debug, Clone, Copy, Default)]
pub struct PlayoutStats {
    pub pushed: u64,
    pub dropped: u64,
    pub played: u64,
    pub underruns: u64,
    pub queued_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NextFrame {
    NotReady,
    Frame(Vec<i16>),
    Underrun,
}

/// Bounded playout buffer. Frames are 10 ms of interleaved stereo i16.
/// Playback starts once `prefill_frames` are queued; if the queue grows past
/// `prefill + 4` frames, oldest frames are dropped so latency cannot build up.
pub struct LegacyPlayout {
    queue: VecDeque<i16>,
    prefill_samples: usize,
    max_samples: usize,
    started: bool,
    pushed: u64,
    dropped: u64,
    played: u64,
    underruns: u64,
}

impl LegacyPlayout {
    pub fn new(buffer_ms: u32) -> Self {
        let prefill_frames =
            ((buffer_ms.max(1) + FRAME_MS as u32 - 1) / FRAME_MS as u32).max(1) as usize;
        let max_frames = prefill_frames + 4;
        Self {
            queue: VecDeque::with_capacity(max_frames * FRAME_I16_SAMPLES),
            prefill_samples: prefill_frames * FRAME_I16_SAMPLES,
            max_samples: max_frames * FRAME_I16_SAMPLES,
            started: false,
            pushed: 0,
            dropped: 0,
            played: 0,
            underruns: 0,
        }
    }

    pub fn push(&mut self, frame: Vec<i16>) {
        self.pushed += 1;
        self.queue.extend(frame);
        while self.queue.len() > self.max_samples {
            for _ in 0..FRAME_I16_SAMPLES {
                self.queue.pop_front();
            }
            self.dropped += 1;
        }
    }

    fn ready(&mut self) -> bool {
        if !self.started && self.queue.len() >= self.prefill_samples {
            self.started = true;
        }
        self.started
    }

    /// For frame-paced playback (Linux): returns exactly one 10 ms frame, or
    /// NotReady before prefill / Underrun when the queue ran dry.
    pub fn next_frame(&mut self) -> NextFrame {
        if !self.ready() {
            return NextFrame::NotReady;
        }
        if self.queue.is_empty() {
            self.underruns += 1;
            return NextFrame::Underrun;
        }
        let mut out = vec![0i16; FRAME_I16_SAMPLES];
        let n = self.queue.len().min(FRAME_I16_SAMPLES);
        for s in out.iter_mut().take(n) {
            *s = self.queue.pop_front().unwrap();
        }
        self.played += 1;
        NextFrame::Frame(out)
    }

    /// For callback-driven playback (Windows/WASAPI): fill `out` with whatever
    /// is queued, zero-filling on underrun.
    pub fn fill_f32(&mut self, out: &mut [f32]) -> bool {
        if !self.ready() {
            for v in out.iter_mut() {
                *v = 0.0;
            }
            return false;
        }
        let mut underrun = false;
        let mut consumed = 0usize;
        for v in out.iter_mut() {
            match self.queue.pop_front() {
                Some(s) => {
                    *v = s as f32 / 32768.0;
                    consumed += 1;
                }
                None => {
                    *v = 0.0;
                    underrun = true;
                }
            }
        }
        self.played += (consumed / FRAME_I16_SAMPLES) as u64;
        if underrun {
            self.underruns += 1;
        }
        true
    }

    pub fn stats(&self) -> PlayoutStats {
        let ms = self.queue.len() as u64 * 1000 / (SAMPLE_RATE as u64 * CHANNELS as u64);
        PlayoutStats {
            pushed: self.pushed,
            dropped: self.dropped,
            played: self.played,
            underruns: self.underruns,
            queued_ms: ms as u32,
        }
    }
}

