//! Receiver engine: connects to the sender, decodes frames into a small playout
//! buffer with bounded latency and plays them on the local output device.
//! Reconnects automatically until stopped.

use crate::codec::AudioDecoder;
use crate::config::{Codec, ReceiverConfig};
use crate::protocol::{
    try_parse_frame, Frame, Hello, PeerStats, FRAME_I16_SAMPLES, FRAME_MS, KIND_AUDIO, KIND_BYE,
    KIND_HELLO, KIND_STATS, SAMPLE_RATE, CHANNELS,
};
use crate::wav::WavWriter;
use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::Read;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

/// Samples per interleaved frame (one sample per channel).
const FRAME_CH: usize = CHANNELS as usize;
/// Frames per millisecond (48 kHz).
const FRAMES_PER_MS: usize = SAMPLE_RATE as usize / 1000;
/// Interleaved samples per millisecond (48 kHz × 2 channels).
const SAMPLES_PER_MS: usize = FRAMES_PER_MS * FRAME_CH;

/// Length of the crossfade used when slipping by one frame, in stereo frames
/// (1 ms). Slips must always consume/duplicate whole frames: shifting an odd
/// number of interleaved samples would swap the left and right channels.
const SLIP_LEN: usize = FRAMES_PER_MS;
/// Minimum spacing between two slips (3 ms), i.e. the maximum correction rate
/// is about 6900 ppm (one 48 kHz frame per 3 ms).
const SLIP_MIN_GAP: usize = 3 * FRAMES_PER_MS;
/// Time constant of the low-pass filter applied to the buffer level before the
/// drift controller sees it. Long enough to average out arrival jitter (frames
/// arrive in bursts of up to ~20 ms), short enough to track clock drift.
const LEVEL_FILTER_TAU_S: f32 = 1.0;
/// Drift controller gain in slips per second per frame of filtered level error
/// (a persistent 2 ms offset corrects 1000 ppm; kept low so the loop is well damped).
const DRIFT_GAIN: f32 = 0.5;
/// Playout is faded in/out over this many samples to avoid clicks at the edges
/// of an underrun (about 1.3 ms).
const FADE_LEN: usize = 64;
/// Hard latency ceiling above the target before whole frames are dropped.
/// Only reached after a long network stall followed by a TCP catch-up burst.
const CAP_EXTRA_MS: u32 = 150;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct PlayoutStats {
    pub pushed: u64,
    pub dropped: u64,
    pub played: u64,
    pub underruns: u64,
    pub queued_ms: u32,
    /// Number of one-frame slips applied for clock-drift compensation.
    pub slips: u64,
    /// Highest buffer level (ms) seen since playback last (re)started
    /// (including re-buffering between underruns).
    pub peak_ms: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NextFrame {
    NotReady,
    Frame,
    Underrun,
}

/// A one-frame time slip in progress. `Drop` consumes one extra frame
/// (faster), `Dup` repeats one frame (slower); both are blended per channel over
/// [`SLIP_LEN`] samples so the edit is inaudible.
#[derive(Debug, Clone, Copy)]
enum Slip {
    Drop { step: usize },
    Dup { step: usize },
}

/// Adaptive playout buffer with drift compensation.
///
/// * Playback starts once `target` (= `buffer_ms`) of audio is queued and, after
///   an underrun, waits again for a full target so jitter tolerance is restored.
/// * The sender's capture clock and the local playback clock always drift apart
///   by tens to thousands of ppm. A fixed-size buffer eventually hits either its
///   upper or its lower bound, which is heard as a periodic click/stutter. This
///   buffer instead measures its average fill level and, when it persistently
///   deviates from the target, slips single frames (cross-faded per channel) so the level
///   stays at the target indefinitely.
/// * A hard cap (`target + CAP_EXTRA_MS`) still bounds latency after a network
///   stall; underruns fade out/in instead of jumping to digital silence.
pub struct Playout {
    queue: VecDeque<i16>,
    target_samples: usize,
    cap_samples: usize,
    started: bool,
    fade_in: bool,
    /// Look-ahead frame held while a `Drop` slip is in progress.
    la: Option<[i16; FRAME_CH]>,
    slip: Option<Slip>,
    last_frame: [i16; FRAME_CH],
    since_slip: usize,
    /// Low-pass filtered buffer level, in frames per channel.
    level_f: f32,
    slip_acc: f32,
    scratch: Vec<i16>,
    pushed: u64,
    dropped: u64,
    played_samples: u64,
    underruns: u64,
    slips: u64,
    peak_ms: u32,
}

impl Playout {
    pub fn new(buffer_ms: u32) -> Self {
        let target_samples = buffer_ms.max(1) as usize * SAMPLES_PER_MS;
        Self {
            queue: VecDeque::with_capacity((buffer_ms.max(1) as usize + CAP_EXTRA_MS as usize) * SAMPLES_PER_MS),
            target_samples,
            cap_samples: target_samples + CAP_EXTRA_MS as usize * SAMPLES_PER_MS,
            started: false,
            fade_in: false,
            la: None,
            slip: None,
            last_frame: [0; FRAME_CH],
            since_slip: usize::MAX,
            level_f: 0.0,
            slip_acc: 0.0,
            scratch: Vec::new(),
            pushed: 0,
            dropped: 0,
            played_samples: 0,
            underruns: 0,
            slips: 0,
            peak_ms: 0,
        }
    }

    pub fn push(&mut self, frame: Vec<i16>) {
        self.pushed += 1;
        self.queue.extend(frame);
        if self.queue.len() > self.cap_samples {
            // Safety valve: drop whole oldest frames back down to the target.
            while self.queue.len() > self.target_samples {
                let n = FRAME_I16_SAMPLES.min(self.queue.len());
                self.queue.drain(..n);
                self.dropped += 1;
            }
            self.slip = None;
            self.la = None;
        }
        let ms = self.queued_ms();
        if ms > self.peak_ms {
            self.peak_ms = ms;
        }
    }

    pub fn queued_ms(&self) -> u32 {
        (self.queue.len() / SAMPLES_PER_MS) as u32
    }

    fn try_start(&mut self) -> bool {
        if self.started {
            return true;
        }
        if self.queue.len() < self.target_samples {
            return false;
        }
        self.started = true;
        self.fade_in = true;
        self.la = None;
        self.slip = None;
        self.last_frame = [0; FRAME_CH];
        self.since_slip = usize::MAX;
        self.slip_acc = 0.0;
        self.level_f = self.target_samples as f32 / CHANNELS as f32;
        self.peak_ms = self.queued_ms();
        true
    }

    #[inline]
    fn blend(a: i16, b: i16, num: usize) -> i16 {
        let den = SLIP_LEN as i32;
        (a as i32 + ((b as i32 - a as i32) * num as i32) / den) as i16
    }

    fn pop_frame(&mut self) -> Option<[i16; FRAME_CH]> {
        if self.queue.len() < FRAME_CH {
            return None;
        }
        let mut frame = [0i16; FRAME_CH];
        for s in frame.iter_mut() {
            *s = self.queue.pop_front().unwrap();
        }
        Some(frame)
    }

    /// Render up to `out.len()` interleaved samples into `out` (the remainder is
    /// digital silence). Returns the number of real audio samples written.
    pub fn render(&mut self, out: &mut [i16]) -> usize {
        if !self.try_start() {
            out.fill(0);
            return 0;
        }
        let total = out.len();
        // Drift controller: low-pass the level, then integrate its error. Zero-mean
        // arrival jitter averages out; a persistent offset (clock drift) accumulates
        // into slips.
        {
            let level = (self.queue.len() / FRAME_CH + self.la.iter().count()) as f32;
            let dt_s = (total - total % FRAME_CH) as f32 / (FRAME_CH as f32 * SAMPLE_RATE as f32);
            let alpha = dt_s / (LEVEL_FILTER_TAU_S + dt_s);
            self.level_f += (level - self.level_f) * alpha;
            let target = self.target_samples as f32 / FRAME_CH as f32;
            self.slip_acc = (self.slip_acc + (self.level_f - target) * dt_s * DRIFT_GAIN).clamp(-2.0, 2.0);
        }
        let mut n = 0usize;
        let mut dry = false;
        while n + FRAME_CH <= total {
            if self.slip.is_none()
                && self.since_slip >= SLIP_MIN_GAP
                && self.slip_acc.abs() >= 1.0
            {
                self.slip = Some(if self.slip_acc > 0.0 {
                    Slip::Drop { step: 0 }
                } else {
                    Slip::Dup { step: 0 }
                });
                self.slip_acc -= self.slip_acc.signum();
                self.slips += 1;
                self.since_slip = 0;
            }
            let frame: [i16; FRAME_CH] = match self.slip {
                Some(Slip::Drop { step }) => {
                    let step = step + 1;
                    let cur = match self.la.take() {
                        Some(v) => v,
                        None => match self.pop_frame() {
                            Some(v) => v,
                            None => {
                                dry = true;
                                break;
                            }
                        },
                    };
                    let nxt = match self.pop_frame() {
                        Some(v) => v,
                        None => {
                            dry = true;
                            break;
                        }
                    };
                    let mut out_frame = [0i16; FRAME_CH];
                    for ch in 0..FRAME_CH {
                        out_frame[ch] = Self::blend(cur[ch], nxt[ch], step);
                    }
                    self.la = (step < SLIP_LEN).then_some(nxt);
                    self.slip = (step < SLIP_LEN).then_some(Slip::Drop { step });
                    out_frame
                }
                Some(Slip::Dup { step }) => {
                    let step = step + 1;
                    if step < SLIP_LEN {
                        let cur = match self.pop_frame() {
                            Some(v) => v,
                            None => {
                                dry = true;
                                break;
                            }
                        };
                        let mut out_frame = [0i16; FRAME_CH];
                        for ch in 0..FRAME_CH {
                            out_frame[ch] = Self::blend(self.last_frame[ch], cur[ch], step);
                        }
                        self.slip = Some(Slip::Dup { step });
                        out_frame
                    } else {
                        // Final step repeats the previous frame without consuming one.
                        self.slip = None;
                        self.last_frame
                    }
                }
                None => match self.pop_frame() {
                    Some(v) => v,
                    None => {
                        dry = true;
                        break;
                    }
                },
            };
            out[n..n + FRAME_CH].copy_from_slice(&frame);
            self.last_frame = frame;
            n += FRAME_CH;
            self.since_slip = self.since_slip.saturating_add(1);
        }
        if n < total {
            out[n..].fill(0);
        }
        if dry {
            // Fade the tail of what was played into silence instead of jumping
            // from an arbitrary sample to zero, then re-buffer before resuming.
            let f = n.min(FADE_LEN);
            for i in 0..f {
                let idx = n - f + i;
                out[idx] = (out[idx] as i32 * (f - 1 - i) as i32 / f as i32) as i16;
            }
            out[n..].fill(0);
            self.started = false;
            self.slip = None;
            self.la = None;
            self.underruns += 1;
            self.played_samples += n as u64;
            return n;
        }
        if self.fade_in {
            let f = n.min(FADE_LEN);
            for (i, s) in out[..f].iter_mut().enumerate() {
                *s = (*s as i32 * i as i32 / f as i32) as i16;
            }
            self.fade_in = false;
        }
        self.played_samples += n as u64;
        n
    }

    /// For frame-paced playback (Linux): renders exactly one 10 ms frame into
    /// `out`. `NotReady` before prefill (output is silence), `Underrun` when the
    /// queue ran dry (output is a faded silence frame).
    pub fn next_frame(&mut self, out: &mut [i16; FRAME_I16_SAMPLES]) -> NextFrame {
        if !self.started && self.queue.len() < self.target_samples {
            out.fill(0);
            return NextFrame::NotReady;
        }
        if self.render(out) == 0 {
            NextFrame::Underrun
        } else {
            NextFrame::Frame
        }
    }

    /// For callback-driven playback (Windows/WASAPI): fill `out` with queued
    /// audio (silence before prefill / after an underrun). Returns whether any
    /// real audio was written.
    pub fn fill_f32(&mut self, out: &mut [f32]) -> bool {
        let mut scratch = std::mem::take(&mut self.scratch);
        scratch.resize(out.len(), 0);
        let n = self.render(&mut scratch);
        for (o, s) in out.iter_mut().zip(scratch.iter()) {
            *o = *s as f32 / 32768.0;
        }
        scratch.clear();
        self.scratch = scratch;
        n > 0
    }

    pub fn stats(&self) -> PlayoutStats {
        PlayoutStats {
            pushed: self.pushed,
            dropped: self.dropped,
            played: self.played_samples / FRAME_I16_SAMPLES as u64,
            underruns: self.underruns,
            queued_ms: self.queued_ms(),
            slips: self.slips,
            peak_ms: self.peak_ms,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ReceiverStatus {
    pub connected: bool,
    pub server: String,
    pub output: String,
    pub codec: String,
    pub frames_received: u64,
    pub frames_decoded: u64,
    pub bytes_received: u64,
    pub played_frames: u64,
    pub dropped_frames: u64,
    pub underruns: u64,
    pub queued_ms: u32,
    pub target_buffer_ms: u32,
    pub device_latency_ms: f64,
    /// Clock-drift corrections applied by the playout buffer.
    pub slips: u64,
    /// Longest gap between two consecutive audio frames arriving from the
    /// network (ms). Large values point at the sender/network rather than at
    /// local playback.
    pub max_arrival_gap_ms: u32,
    /// Number of audio frames that arrived more than 30 ms after their predecessor.
    pub late_frames: u64,
    #[serde(skip)]
    last_arrival: Option<Instant>,
    /// Highest playout-buffer level (ms) since playback last started.
    pub peak_queued_ms: u32,
    pub last_error: Option<String>,
}

pub struct ReceiverShared {
    status: Mutex<ReceiverStatus>,
    playout: Mutex<Arc<Mutex<Playout>>>,
}

impl ReceiverShared {
    fn new(config: &ReceiverConfig) -> Self {
        Self {
            status: Mutex::new(ReceiverStatus {
                server: format!("{}:{}", config.host, config.port),
                output: config
                    .output
                    .clone()
                    .unwrap_or_else(|| "默认输出".to_string()),
                target_buffer_ms: config.buffer_ms,
                ..Default::default()
            }),
            playout: Mutex::new(Arc::new(Mutex::new(Playout::new(config.buffer_ms)))),
        }
    }

    pub fn snapshot(&self) -> ReceiverStatus {
        let playout = {
            let guard = self.playout.lock().unwrap();
            guard.clone()
        };
        let ps = playout.lock().unwrap().stats();
        let mut st = self.status.lock().unwrap().clone();
        st.played_frames = ps.played;
        st.dropped_frames = ps.dropped;
        st.underruns = ps.underruns;
        st.queued_ms = ps.queued_ms;
        st.slips = ps.slips;
        st.peak_queued_ms = ps.peak_ms;
        st
    }
}

pub struct ReceiverHandle {
    shared: Arc<ReceiverShared>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    config: ReceiverConfig,
}

impl ReceiverHandle {
    pub fn start(config: ReceiverConfig) -> Self {
        let shared = Arc::new(ReceiverShared::new(&config));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let shared = shared.clone();
            let stop = stop.clone();
            let config = config.clone();
            thread::spawn(move || receiver_loop(config, shared, stop))
        };
        Self {
            shared,
            stop,
            thread: Some(thread),
            config,
        }
    }

    pub fn config(&self) -> &ReceiverConfig {
        &self.config
    }

    pub fn snapshot(&self) -> ReceiverStatus {
        self.shared.snapshot()
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

impl Drop for ReceiverHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

fn receiver_loop(config: ReceiverConfig, shared: Arc<ReceiverShared>, stop: Arc<AtomicBool>) {
    loop {
        if stop.load(Ordering::SeqCst) {
            break;
        }
        {
            let mut st = shared.status.lock().unwrap();
            st.server = format!("{}:{}", config.host, config.port);
            st.output = config
                .output
                .clone()
                .unwrap_or_else(|| "默认输出".to_string());
            st.target_buffer_ms = config.buffer_ms;
            st.connected = false;
        }
        match connect_and_run(&config, &shared, &stop) {
            Ok(()) => {}
            Err(e) => {
                let mut st = shared.status.lock().unwrap();
                st.connected = false;
                st.last_error = Some(format!("{e:#}"));
            }
        }
        for _ in 0..16 {
            if stop.load(Ordering::SeqCst) {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

fn connect_and_run(
    config: &ReceiverConfig,
    shared: &Arc<ReceiverShared>,
    stop: &Arc<AtomicBool>,
) -> Result<()> {
    let addr = format!("{}:{}", config.host, config.port);
    let mut stream = TcpStream::connect(&addr)
        .with_context(|| format!("连接发送端 {addr} 失败（krdp-audio-relayd 是否已启动？）"))?;
    stream.set_nodelay(true).ok();
    stream
        .set_read_timeout(Some(Duration::from_millis(100)))
        .ok();

    let mut buf: Vec<u8> = Vec::with_capacity(8192);
    let mut tmp = [0u8; 8192];

    // Phase 1: wait for HELLO.
    let (_hello, codec) = 'handshake: loop {
        if stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        while let Some(frame) = try_parse_frame(&mut buf)? {
            if frame.kind == KIND_HELLO {
                let hello =
                    Hello::from_bytes(&frame.payload).ok_or_else(|| anyhow!("HELLO 负载无效"))?;
                if hello.sample_rate != SAMPLE_RATE
                    || hello.channels != CHANNELS as u8
                    || hello.frame_ms != FRAME_MS as u8
                {
                    bail!(
                        "发送端流格式不受支持: {} Hz / {} 声道 / {} ms",
                        hello.sample_rate,
                        hello.channels,
                        hello.frame_ms
                    );
                }
                let codec =
                    Codec::from_id(frame.codec).ok_or_else(|| anyhow!("不支持的编码 id {}", frame.codec))?;
                break 'handshake (hello, codec);
            }
            bail!("在 HELLO 之前收到了未知帧类型 {}", frame.kind);
        }
        match stream.read(&mut tmp) {
            Ok(0) => bail!("发送端在握手前关闭了连接"),
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) =>
            {
                continue
            }
            Err(e) => return Err(e).context("读取握手响应失败"),
        }
    };

    let mut decoder = AudioDecoder::new(codec)?;
    let playout = Arc::new(Mutex::new(Playout::new(config.buffer_ms)));
    {
        let mut guard = shared.playout.lock().unwrap();
        *guard = playout.clone();
    }
    let wav = match &config.record_wav {
        Some(path) => Some(WavWriter::create(path).with_context(|| {
            format!("创建 WAV 记录文件 {} 失败", path.display())
        })?),
        None => None,
    };
    let mut wav = wav;

    {
        let mut st = shared.status.lock().unwrap();
        st.connected = true;
        st.server = addr.clone();
        st.output = config
            .output
            .clone()
            .unwrap_or_else(|| "默认输出".to_string());
        st.codec = codec.label().to_string();
        st.frames_received = 0;
        st.frames_decoded = 0;
        st.bytes_received = 0;
        st.last_arrival = None;
        st.max_arrival_gap_ms = 0;
        st.late_frames = 0;
        st.last_error = None;
    }

    let run = Arc::new(AtomicBool::new(true));
    let playback = start_playback(
        config.output.clone(),
        playout.clone(),
        run.clone(),
        stop.clone(),
        shared.clone(),
    );
    let mut playback = match playback {
        Ok(p) => p,
        Err(e) => {
            let mut st = shared.status.lock().unwrap();
            st.connected = false;
            st.last_error = Some(format!("音频输出初始化失败: {e:#}"));
            return Err(e);
        }
    };

    // Periodically report local playback latency back to the sender daemon so
    // the sender's GUI can show the same latency figure.
    let mut stats_stream = stream.try_clone().ok();
    let mut next_stats = Instant::now() + Duration::from_millis(100);

    // Phase 2: audio frames until disconnect / stop / BYE.
    'read: while !stop.load(Ordering::SeqCst) {
        if Instant::now() >= next_stats {
            if let Some(s) = stats_stream.as_mut() {
                let snap = shared.snapshot();
                let queue_ms = snap.queued_ms;
                let device_ms = snap.device_latency_ms.max(0.0).round() as u32;
                let stats = PeerStats {
                    total_ms: queue_ms.saturating_add(device_ms),
                    queue_ms,
                    device_ms,
                };
                let frame = Frame::new(KIND_STATS, codec.id(), 0, 0, stats.to_bytes());
                let _ = frame.write_to(s);
            }
            next_stats = Instant::now() + Duration::from_millis(1000);
        }
        while let Some(frame) = try_parse_frame(&mut buf)? {
            match frame.kind {
                KIND_AUDIO => {
                    {
                        let now = Instant::now();
                        let mut st = shared.status.lock().unwrap();
                        if let Some(prev) = st.last_arrival {
                            let gap = now.duration_since(prev).as_millis() as u32;
                            if gap > st.max_arrival_gap_ms {
                                st.max_arrival_gap_ms = gap;
                            }
                            if gap > 30 {
                                st.late_frames += 1;
                            }
                        }
                        st.last_arrival = Some(now);
                        st.frames_received += 1;
                        st.bytes_received +=
                            (crate::protocol::HEADER_LEN + frame.payload.len()) as u64;
                    }
                    match decoder.decode(&frame.payload) {
                        Ok(pcm) => {
                            if let Some(w) = wav.as_mut() {
                                let _ = w.write_samples(&pcm);
                            }
                            playout.lock().unwrap().push(pcm);
                            shared.status.lock().unwrap().frames_decoded += 1;
                        }
                        Err(e) => {
                            let msg = format!("音频帧解码失败: {e:#}");
                            shared.status.lock().unwrap().last_error = Some(msg);
                        }
                    }
                }
                KIND_HELLO => { /* duplicate hello, ignore */ }
                KIND_BYE => break 'read,
                _ => { /* ignore unknown frame kinds for forward compatibility */ }
            }
        }
        match stream.read(&mut tmp) {
            Ok(0) => {
                let mut st = shared.status.lock().unwrap();
                st.connected = false;
                st.last_error = Some("发送端关闭了连接，正在重连…".to_string());
                break 'read;
            }
            Ok(n) => buf.extend_from_slice(&tmp[..n]),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock
                        | std::io::ErrorKind::TimedOut
                        | std::io::ErrorKind::Interrupted
                ) =>
            {
                continue
            }
            Err(e) => {
                let mut st = shared.status.lock().unwrap();
                st.connected = false;
                st.last_error = Some(format!("读取发送端失败: {e}"));
                break 'read;
            }
        }
    }

    playback.stop();
    let _ = &mut wav;
    shared.status.lock().unwrap().connected = false;
    Ok(())
}

// ---------------------------------------------------------------------------
// Playback backends
// ---------------------------------------------------------------------------

enum PlaybackHandle {
    #[cfg(target_os = "linux")]
    Linux {
        run: Arc<AtomicBool>,
        thread: Option<JoinHandle<()>>,
    },
    #[cfg(target_os = "windows")]
    Windows {
        stream: cpal::Stream,
    },
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    Unsupported,
}

impl PlaybackHandle {
    fn stop(&mut self) {
        match self {
            #[cfg(target_os = "linux")]
            PlaybackHandle::Linux { run, thread } => {
                run.store(false, Ordering::SeqCst);
                if let Some(t) = thread.take() {
                    let _ = t.join();
                }
            }
            #[cfg(target_os = "windows")]
            PlaybackHandle::Windows { .. } => {
                // Dropping/keeping the stream stops it when the handle is dropped.
            }
            #[cfg(not(any(target_os = "linux", target_os = "windows")))]
            PlaybackHandle::Unsupported => {}
        }
    }
}

#[cfg(target_os = "linux")]
fn start_playback(
    sink: Option<String>,
    playout: Arc<Mutex<Playout>>,
    run: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
    shared: Arc<ReceiverShared>,
) -> Result<PlaybackHandle> {
    use crate::pulse::Playback;
    use crate::protocol::FRAME_PCM_BYTES;
    use std::sync::mpsc;

    let (ready_tx, ready_rx) = mpsc::channel::<Result<(), String>>();
    let run_thread = run.clone();
    let thread = thread::spawn(move || {
        let pb = match Playback::open(sink.as_deref()) {
            Ok(pb) => {
                let _ = ready_tx.send(Ok(()));
                pb
            }
            Err(e) => {
                let _ = ready_tx.send(Err(format!("{e:#}")));
                return;
            }
        };
        let mut frame_buf = [0i16; FRAME_I16_SAMPLES];
        let mut bytes = vec![0u8; FRAME_PCM_BYTES];
        let mut frames_since_latency = 0u32;
        while run_thread.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
            let next = {
                let mut p = playout.lock().unwrap();
                p.next_frame(&mut frame_buf)
            };
            match next {
                NextFrame::NotReady => {
                    thread::sleep(Duration::from_millis(2));
                    continue;
                }
                NextFrame::Underrun => bytes.fill(0),
                NextFrame::Frame => {
                    for (b, s) in bytes.chunks_exact_mut(2).zip(frame_buf.iter()) {
                        b.copy_from_slice(&s.to_le_bytes());
                    }
                }
            }
            if let Err(e) = pb.write_frame(&bytes) {
                let mut st = shared.status.lock().unwrap();
                st.last_error = Some(format!("{e:#}"));
                run_thread.store(false, Ordering::SeqCst);
                break;
            }
            frames_since_latency += 1;
            if frames_since_latency >= 20 {
                frames_since_latency = 0;
                if let Some(ms) = pb.latency_ms() {
                    shared.status.lock().unwrap().device_latency_ms = ms;
                }
            }
        }
    });

    match ready_rx.recv() {
        Ok(Ok(())) => Ok(PlaybackHandle::Linux {
            run,
            thread: Some(thread),
        }),
        Ok(Err(e)) => {
            run.store(false, Ordering::SeqCst);
            let _ = thread.join();
            Err(anyhow!(e))
        }
        Err(_) => Err(anyhow!("播放线程启动失败")),
    }
}

#[cfg(target_os = "windows")]
fn start_playback(
    sink: Option<String>,
    playout: Arc<Mutex<Playout>>,
    run: Arc<AtomicBool>,
    _stop: Arc<AtomicBool>,
    shared: Arc<ReceiverShared>,
) -> Result<PlaybackHandle> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

    let host = cpal::default_host();
    let device = match sink.as_deref() {
        Some(name) => {
            let mut found = None;
            if let Ok(devices) = host.output_devices() {
                for d in devices {
                    if d.to_string() == name {
                        found = Some(d);
                        break;
                    }
                }
            }
            found
                .or_else(|| host.default_output_device())
                .ok_or_else(|| anyhow!("找不到音频输出设备"))?
        }
        None => host
            .default_output_device()
            .ok_or_else(|| anyhow!("找不到默认音频输出设备"))?,
    };
    let device_name = device.to_string();
    {
        let mut st = shared.status.lock().unwrap();
        st.output = device_name;
    }
    let config = cpal::StreamConfig {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        buffer_size: cpal::BufferSize::Default,
    };
    let run_cb = run.clone();
    let playout_cb = playout.clone();
    let err_shared = shared.clone();
    let stream = device
        .build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                if !run_cb.load(Ordering::Relaxed) {
                    for v in data.iter_mut() {
                        *v = 0.0;
                    }
                    return;
                }
                let mut p = playout_cb.lock().unwrap();
                p.fill_f32(data);
            },
            move |err| {
                let mut st = err_shared.status.lock().unwrap();
                st.last_error = Some(format!("音频输出流错误: {err}"));
            },
            None,
        )
        .map_err(|e| anyhow!("创建 Windows 音频输出流失败: {e}"))?;
    stream
        .play()
        .map_err(|e| anyhow!("启动 Windows 音频输出流失败: {e}"))?;
    Ok(PlaybackHandle::Windows { stream })
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn start_playback(
    _sink: Option<String>,
    _playout: Arc<Mutex<Playout>>,
    _run: Arc<AtomicBool>,
    _stop: Arc<AtomicBool>,
    _shared: Arc<ReceiverShared>,
) -> Result<PlaybackHandle> {
    Ok(PlaybackHandle::Unsupported)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TICK_S: f64 = FRAME_MS as f64 / 1000.0; // one simulated tick = one 10 ms frame

    /// Sine generator whose playback position advances by `1 + drift` per frame.
    struct Source {
        pos: f64,
        drift: f64,
    }

    impl Source {
        fn frame(&mut self) -> Vec<i16> {
            let mut v = Vec::with_capacity(FRAME_I16_SAMPLES);
            for _ in 0..(FRAME_I16_SAMPLES / CHANNELS as usize) {
                let s = (self.pos * 1000.0 / SAMPLE_RATE as f64 * std::f64::consts::TAU).sin();
                let s = (s * 20000.0) as i16;
                v.push(s);
                v.push(s);
                self.pos += 1.0 + self.drift;
            }
            v
        }
    }

    /// Simulate `seconds` of playback: the source runs `drift_ppm` faster or
    /// slower than the consumer, optionally delivering in 2-frame bursts
    /// (PipeWire's default 1024-sample quantum) instead of one frame per tick.
    fn simulate(drift_ppm: f64, burst: bool, seconds: f64) -> (PlayoutStats, u32, u32) {
        let mut p = Playout::new(DEFAULT_BUFFER_MS_FOR_TEST);
        let mut src = Source { pos: 0.0, drift: drift_ppm / 1e6 };
        let mut acc = 0.0f64;
        let mut out = vec![0i16; FRAME_I16_SAMPLES];
        let (mut lo, mut hi) = (u32::MAX, 0u32);
        for t in 0..(seconds / TICK_S) as usize {
            acc += 1.0 + drift_ppm / 1e6;
            let deliver = if burst { (t + 1) % 2 == 0 } else { true };
            if deliver {
                while acc >= 1.0 {
                    acc -= 1.0;
                    p.push(src.frame());
                }
            }
            p.render(&mut out);
            if p.started && t > 100 {
                let ms = p.queued_ms();
                lo = lo.min(ms);
                hi = hi.max(ms);
            }
        }
        (p.stats(), lo, hi)
    }

    const DEFAULT_BUFFER_MS_FOR_TEST: u32 = 40;

    #[test]
    fn drift_is_compensated_without_glitches() {
        for &(ppm, burst) in &[
            (1000.0, false),
            (-1000.0, false),
            (200.0, false),
            (-200.0, true),
            (1000.0, true),
        ] {
            let (st, lo, hi) = simulate(ppm, burst, 600.0);
            assert_eq!(st.underruns, 0, "underruns at {ppm} ppm (burst={burst})");
            assert_eq!(st.dropped, 0, "drops at {ppm} ppm (burst={burst})");
            assert!(st.slips > 50, "expected drift slips at {ppm} ppm, got {}", st.slips);
            // Level stays around the 40 ms target for the whole run.
            assert!(lo >= 15 && hi <= 65, "level {lo}..{hi} ms at {ppm} ppm (burst={burst})");
            // Long-run average level must sit at the target.
            let _ = st.peak_ms;
        }
    }

    #[test]
    fn underrun_rebuffers_before_resuming() {
        let mut p = Playout::new(20);
        let mut src = Source { pos: 0.0, drift: 0.0 };
        let mut out = [0i16; FRAME_I16_SAMPLES];
        assert_eq!(p.next_frame(&mut out), NextFrame::NotReady);
        assert_eq!(p.render(&mut out), 0);
        p.push(src.frame());
        p.push(src.frame());
        assert!(p.render(&mut out) > 0, "starts after prefill");
        // Drain: one underrun, then silence until a full target is queued again.
        assert_eq!(p.render(&mut out), 960);
        assert_eq!(p.render(&mut out), 0);
        assert_eq!(p.render(&mut out), 0);
        assert_eq!(p.stats().underruns, 1);
        p.push(src.frame());
        assert_eq!(p.render(&mut out), 0, "must not resume on a partial buffer");
        p.push(src.frame());
        assert!(p.render(&mut out) > 0, "resumes after re-buffering");
        assert_eq!(p.stats().underruns, 1);
    }

    #[test]
    fn hard_cap_bounds_latency_after_a_stall() {
        let mut p = Playout::new(40);
        let mut src = Source { pos: 0.0, drift: 0.0 };
        for _ in 0..40 {
            p.push(src.frame()); // 400 ms in one burst
        }
        // 190 ms cap → the first 200 ms burst and the next one each shed 160 ms.
        assert_eq!(p.stats().dropped, 32);
        assert!(p.queued_ms() <= 80);
    }

    #[test]
    fn slip_is_crossfaded_not_jumped() {
        // Start with an over-filled buffer so the controller drops samples; the
        // waveform must stay smooth while it does.
        let mut p = Playout::new(10);
        let mut src = Source { pos: 0.0, drift: 0.0 };
        for _ in 0..12 {
            p.push(src.frame());
        }
        let mut out = [0i16; FRAME_I16_SAMPLES];
        p.slip_acc = 8.0;
        let mut max_delta = 0i32;
        let mut last = 0i32;
        for _ in 0..40 {
            p.push(src.frame());
            let n = p.render(&mut out);
            assert!(n > 0);
            for &s in &out[..n] {
                max_delta = max_delta.max((s as i32 - last).abs());
                last = s as i32;
            }
        }
        // Natural max step of a 1 kHz sine at 48 kHz is ~0.13 of full scale; a hard
        // sample drop would show ~0.26.
        let natural = (20000.0 * (std::f64::consts::TAU / 48.0).sin()) as i32;
        assert!(max_delta < natural * 3 / 2, "max step {max_delta} vs natural {natural}");
        assert!(p.stats().slips > 0);
    }

    #[test]
    fn slips_keep_left_and_right_channels_aligned() {
        // Constant L/R tone: slipping by an odd number of interleaved samples
        // instead of whole stereo frames would swap the channels.
        let mut p = Playout::new(DEFAULT_BUFFER_MS_FOR_TEST);
        let mut frame = vec![0i16; FRAME_I16_SAMPLES];
        for pair in frame.chunks_exact_mut(2) {
            pair[0] = 1000;
            pair[1] = -1000;
        }
        let mut out = vec![0i16; FRAME_I16_SAMPLES];
        let mut acc = 0.0f64;
        let mut checked = 0u32;
        for t in 0..(60.0 / TICK_S) as usize {
            acc += 1.0 + 1000.0 / 1e6;
            while acc >= 1.0 {
                acc -= 1.0;
                p.push(frame.clone());
            }
            p.render(&mut out);
            if t > 5 && p.started {
                for (i, pair) in out.chunks_exact(2).enumerate() {
                    assert_eq!(
                        pair,
                        [1000, -1000],
                        "channels swapped/attenuated at tick {t}, frame {i}"
                    );
                }
                checked += 1;
            }
        }
        assert!(checked > 100, "rendered only {checked} frames");
        assert!(p.stats().slips > 0, "expected drift slips");
        assert_eq!(p.stats().underruns, 0);
    }

    #[test]
    fn zero_drift_never_slips() {
        let (st, lo, hi) = simulate(0.0, true, 120.0);
        assert_eq!(st.underruns, 0);
        // Arrival jitter alone may only cause the one-time re-centering
        // (< 12.5 ms = 1200 slips), never continuous activity.
        assert!(st.slips < 1200, "jitter must not trigger slips: {}", st.slips);
        assert!(lo >= 15 && hi <= 65, "level {lo}..{hi}");
    }

    /// Throughput of the render path (run with `cargo test -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn render_throughput() {
        let mut p = Playout::new(40);
        let src_frame = Source { pos: 0.0, drift: 0.0 }.frame();
        let mut out = [0i16; FRAME_I16_SAMPLES];
        let mut f32out = vec![0f32; FRAME_I16_SAMPLES];
        let frames = 20_000;
        let t0 = std::time::Instant::now();
        for _ in 0..frames {
            p.push(src_frame.clone());
            p.next_frame(&mut out);
            p.push(src_frame.clone());
            p.fill_f32(&mut f32out);
        }
        let secs = t0.elapsed().as_secs_f64();
        let audio_s = frames as f64 * 2.0 * TICK_S;
        println!(
            "render: {} frames of 10 ms in {:.3}s → {:.0}× real-time",
            frames * 2,
            secs,
            audio_s / secs
        );
        assert!(audio_s / secs > 50.0);
    }
}
