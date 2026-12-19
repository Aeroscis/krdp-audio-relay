//! Linux audio backend: capture a PulseAudio/PipeWire monitor source and play
//! to a PulseAudio/PipeWire sink using libpulse-simple with small buffers.

#![cfg(target_os = "linux")]

use crate::protocol::{FRAME_PCM_BYTES, SAMPLE_RATE};
use anyhow::{anyhow, Result};
use libpulse_binding::def::BufferAttr;
use libpulse_binding::sample::{Format, Spec};
use libpulse_binding::stream::Direction;
use libpulse_simple_binding::Simple;

fn spec() -> Spec {
    Spec {
        format: Format::S16le,
        channels: 2,
        rate: SAMPLE_RATE,
    }
}

fn err_text(e: libpulse_binding::error::PAErr) -> String {
    format!("{e}")
}

/// Captures 10 ms s16le stereo frames from a PulseAudio/PipeWire source
/// (e.g. `krdp_audio_relay.monitor`).
pub struct Capture {
    simple: Simple,
}

impl Capture {
    pub fn open(source: &str) -> Result<Self> {
        let attr = BufferAttr {
            maxlength: u32::MAX,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: FRAME_PCM_BYTES as u32,
        };
        let simple = Simple::new(
            None,
            "krdp-audio-relayd",
            Direction::Record,
            Some(source),
            "KRdp Audio Relay capture",
            &spec(),
            None,
            Some(&attr),
        )
        .map_err(|e| anyhow!("打开音频采集源 '{source}' 失败: {}", err_text(e)))?;
        Ok(Self { simple })
    }

    pub fn read_frame(&self, buf: &mut [u8; FRAME_PCM_BYTES]) -> Result<()> {
        self.simple
            .read(buf)
            .map_err(|e| anyhow!("读取音频采集源失败: {}", err_text(e)))
    }
}

/// Plays 10 ms s16le stereo frames to a PulseAudio/PipeWire sink.
pub struct Playback {
    simple: Simple,
}

impl Playback {
    pub fn open(sink: Option<&str>) -> Result<Self> {
        let attr = BufferAttr {
            maxlength: u32::MAX,
            // Keep the server-side target buffer small (~20 ms).
            tlength: (FRAME_PCM_BYTES * 2) as u32,
            prebuf: 0,
            minreq: u32::MAX,
            fragsize: u32::MAX,
        };
        let simple = Simple::new(
            None,
            "krdp-audio-relay",
            Direction::Playback,
            sink,
            "KRdp Audio Relay playback",
            &spec(),
            None,
            Some(&attr),
        )
        .map_err(|e| {
            anyhow!(
                "打开音频输出设备 '{}' 失败: {}",
                sink.unwrap_or("默认输出"),
                err_text(e)
            )
        })?;
        Ok(Self { simple })
    }

    pub fn write_frame(&self, frame: &[u8]) -> Result<()> {
        self.simple
            .write(frame)
            .map_err(|e| anyhow!("写入音频输出设备失败: {}", err_text(e)))
    }

    /// Estimated latency of queued playback data in milliseconds.
    pub fn latency_ms(&self) -> Option<f64> {
        self.simple
            .get_latency()
            .ok()
            .map(|us| us.0 as f64 / 1000.0)
    }
}
