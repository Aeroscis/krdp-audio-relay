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

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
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
pub struct Playout {
    queue: VecDeque<i16>,
    prefill_samples: usize,
    max_samples: usize,
    started: bool,
    pushed: u64,
    dropped: u64,
    played: u64,
    underruns: u64,
}

impl Playout {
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
                        let mut st = shared.status.lock().unwrap();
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
        let silence = vec![0u8; FRAME_PCM_BYTES];
        let mut frames_since_latency = 0u32;
        while run_thread.load(Ordering::Relaxed) && !stop.load(Ordering::Relaxed) {
            let next = {
                let mut p = playout.lock().unwrap();
                p.next_frame()
            };
            let bytes: Vec<u8> = match next {
                NextFrame::NotReady => {
                    thread::sleep(Duration::from_millis(2));
                    continue;
                }
                NextFrame::Underrun => silence.clone(),
                NextFrame::Frame(samples) => {
                    let mut v = Vec::with_capacity(FRAME_PCM_BYTES);
                    for s in &samples {
                        v.extend_from_slice(&s.to_le_bytes());
                    }
                    v
                }
            };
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
