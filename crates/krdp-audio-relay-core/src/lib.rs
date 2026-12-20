//! KRdp Audio Relay — low-latency LAN audio relay companion for KRdp remote desktop.
//!
//! The crate is split into:
//! * [`protocol`] — framed Opus/PCM stream over TCP
//! * [`config`] — JSON configs and path helpers
//! * [`sender`] — Linux sender daemon (`krdp-audio-relayd`)
//! * [`receiver`] — cross-platform receiver engine
//! * [`ipc`] — local Unix-socket control protocol between daemon and UI
//! * [`pulse`] — Linux audio backend (PipeWire/PulseAudio via libpulse-simple)

pub mod autostart;
pub mod codec;
pub mod config;
pub mod i18n;
pub mod ipc;
pub mod protocol;
#[cfg(target_os = "linux")]
pub mod pulse;
pub mod receiver;
pub mod sender;
pub mod wav;

pub use config::{Codec, ReceiverConfig, SenderConfig};
pub use receiver::{ReceiverHandle, ReceiverStatus};
pub use sender::{DaemonOptions, DaemonStatus};
