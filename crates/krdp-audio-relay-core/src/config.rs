//! Configuration, default values and config/runtime path helpers.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const DEFAULT_PORT: u16 = 47800;
pub const DEFAULT_BIND: &str = "0.0.0.0";
pub const VIRTUAL_SINK_NAME: &str = "krdp_audio_relay";
pub const VIRTUAL_SINK_DESCRIPTION: &str = "KRdp Audio Relay (Remote)";
pub const VIRTUAL_SOURCE: &str = "krdp_audio_relay.monitor";
pub const DEFAULT_BUFFER_MS: u32 = 40;
pub const DEFAULT_BITRATE: u32 = 128_000;
pub const MIN_BITRATE: u32 = 6_000;
pub const MAX_BITRATE: u32 = 510_000;
pub const MIN_BUFFER_MS: u32 = 10;
pub const MAX_BUFFER_MS: u32 = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Codec {
    Opus,
    Pcm,
}

impl Default for Codec {
    fn default() -> Self {
        Codec::Opus
    }
}

impl Codec {
    pub fn id(self) -> u8 {
        match self {
            Codec::Opus => 1,
            Codec::Pcm => 2,
        }
    }

    pub fn from_id(id: u8) -> Option<Self> {
        match id {
            1 => Some(Codec::Opus),
            2 => Some(Codec::Pcm),
            _ => None,
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.to_ascii_lowercase().as_str() {
            "opus" => Some(Codec::Opus),
            "pcm" | "pcm_s16le" | "raw" => Some(Codec::Pcm),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Codec::Opus => "Opus",
            Codec::Pcm => "PCM (s16le)",
        }
    }
}

/// Sender (Linux daemon) configuration. Stored in `~/.config/krdp-audio-relay/sender.json`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct SenderConfig {
    /// PipeWire/PulseAudio source to capture. Usually `krdp_audio_relay.monitor`
    /// (the monitor of the optional virtual sink) or `auto_null.monitor`.
    pub source: String,
    /// Address to listen on for receivers.
    pub bind: String,
    pub port: u16,
    pub codec: Codec,
    pub bitrate: u32,
}

impl Default for SenderConfig {
    fn default() -> Self {
        Self {
            source: VIRTUAL_SOURCE.to_string(),
            bind: DEFAULT_BIND.to_string(),
            port: DEFAULT_PORT,
            codec: Codec::Opus,
            bitrate: DEFAULT_BITRATE,
        }
    }
}

impl SenderConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.source.trim().is_empty() {
            return Err("采集源不能为空".into());
        }
        if self.bind.trim().is_empty() {
            return Err("监听地址不能为空".into());
        }
        if self.port == 0 {
            return Err("端口不能为 0".into());
        }
        if self.bitrate < MIN_BITRATE || self.bitrate > MAX_BITRATE {
            return Err(format!("码率需在 {MIN_BITRATE}..={MAX_BITRATE} bps 之间"));
        }
        Ok(())
    }
}

/// Receiver configuration. Stored in `~/.config/krdp-audio-relay/receiver.json` on Linux
/// and `%APPDATA%\krdp-audio-relay\receiver.json` on Windows.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ReceiverConfig {
    pub host: String,
    pub port: u16,
    /// Output device name (PulseAudio sink on Linux, WASAPI device name on Windows).
    /// `None` = default output device.
    pub output: Option<String>,
    /// Playout pre-buffer / target latency in milliseconds.
    pub buffer_ms: u32,
    /// Optional debug: also write decoded PCM to this WAV file.
    pub record_wav: Option<PathBuf>,
}

impl Default for ReceiverConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: DEFAULT_PORT,
            output: None,
            buffer_ms: DEFAULT_BUFFER_MS,
            record_wav: None,
        }
    }
}

impl ReceiverConfig {
    pub fn validate(&self) -> Result<(), String> {
        if self.host.trim().is_empty() {
            return Err("主机地址不能为空".into());
        }
        if self.port == 0 {
            return Err("端口不能为 0".into());
        }
        if self.buffer_ms < MIN_BUFFER_MS || self.buffer_ms > MAX_BUFFER_MS {
            return Err(format!("缓冲需在 {MIN_BUFFER_MS}..={MAX_BUFFER_MS} ms 之间"));
        }
        Ok(())
    }
}

/// Minimal shared UI preferences.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct UiConfig {
    /// Saved UI language code (`zh`, `en`, `ja`, `de`, `fr`, `it`, `es`, `ko`).
    pub language: String,
    /// Whether the user explicitly picked a language in the GUI. When false
    /// (fresh install or migrated legacy `ui.json`) the language is detected
    /// from the system locale on startup.
    pub language_explicit: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            language: String::new(),
            language_explicit: false,
        }
    }
}

impl UiConfig {
    /// Language to use when starting a GUI: an explicitly saved supported
    /// language wins; otherwise auto-detect from the system locale.
    pub fn startup_language(&self) -> &'static str {
        if self.language_explicit {
            if let Some(code) = crate::i18n::normalize_ui_language(&self.language) {
                return code;
            }
        }
        crate::i18n::detect_ui_language()
    }
}

/// `$KRDP_AUDIO_RELAY_CONFIG_DIR`, else `$XDG_CONFIG_HOME/krdp-audio-relay`, else `~/.config/krdp-audio-relay`.
pub fn config_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KRDP_AUDIO_RELAY_CONFIG_DIR") {
        if !d.is_empty() {
            return PathBuf::from(d);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(d) = std::env::var_os("APPDATA") {
            if !d.is_empty() {
                return PathBuf::from(d).join("krdp-audio-relay");
            }
        }
        return home_dir().join("AppData").join("Roaming").join("krdp-audio-relay");
    }
    if let Some(d) = std::env::var_os("XDG_CONFIG_HOME") {
        if !d.is_empty() {
            return PathBuf::from(d).join("krdp-audio-relay");
        }
    }
    home_dir().join(".config").join("krdp-audio-relay")
}

pub fn home_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    let home = std::env::var_os("USERPROFILE");
    #[cfg(not(target_os = "windows"))]
    let home = std::env::var_os("HOME");
    home
        .filter(|d| !d.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn sender_config_path() -> PathBuf {
    config_dir().join("sender.json")
}

pub fn receiver_config_path() -> PathBuf {
    config_dir().join("receiver.json")
}

pub fn ui_config_path() -> PathBuf {
    config_dir().join("ui.json")
}

/// Runtime directory for the daemon's control socket.
pub fn runtime_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("KRDP_AUDIO_RELAY_RUNTIME_DIR") {
        if !d.is_empty() {
            return PathBuf::from(d);
        }
    }
    if let Some(d) = std::env::var_os("XDG_RUNTIME_DIR") {
        let p = PathBuf::from(d);
        if p.is_dir() {
            return p;
        }
    }
    std::env::temp_dir()
}

/// Path of the daemon's Unix control socket (`$KRDP_AUDIO_RELAY_SOCKET` overrides).
pub fn daemon_socket_path() -> PathBuf {
    if let Some(s) = std::env::var_os("KRDP_AUDIO_RELAY_SOCKET") {
        if !s.is_empty() {
            return PathBuf::from(s);
        }
    }
    runtime_dir().join("krdp-audio-relayd.sock")
}

/// Load JSON, falling back to `Default` when missing or unreadable/corrupt.
pub fn load_json_or_default<T: DeserializeOwned + Default>(path: &Path) -> T {
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
        Err(_) => T::default(),
    }
}

/// Write JSON atomically (temp file + rename), creating parent dirs.
pub fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let data = serde_json::to_vec_pretty(value).map_err(io::Error::other)?;
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    fs::write(&tmp, data)?;
    fs::rename(&tmp, path)?;
    Ok(())
}
