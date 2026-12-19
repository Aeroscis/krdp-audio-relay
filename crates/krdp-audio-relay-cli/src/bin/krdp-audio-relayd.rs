//! `krdp-audio-relayd` — Linux sender daemon for KRdp Audio Relay.

use anyhow::{anyhow, Result};
use clap::Parser;
use krdp_audio_relay_core::config::{daemon_socket_path, sender_config_path};
use krdp_audio_relay_core::sender::{run_daemon, DaemonOptions};
use krdp_audio_relay_core::Codec;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "krdp-audio-relayd", version, about = "KRdp Audio Relay 发送端守护进程（Linux）")]
struct Args {
    /// 配置文件路径（默认 ~/.config/krdp-audio-relay/sender.json）
    #[arg(long)]
    config: Option<PathBuf>,
    /// UI 控制 socket 路径（默认 $XDG_RUNTIME_DIR/krdp-audio-relayd.sock）
    #[arg(long)]
    socket: Option<PathBuf>,
    /// 监听地址，覆盖配置
    #[arg(long)]
    bind: Option<String>,
    /// 监听端口，覆盖配置
    #[arg(long)]
    port: Option<u16>,
    /// 采集源（例如 krdp_audio_relay.monitor），覆盖配置
    #[arg(long)]
    source: Option<String>,
    /// 编码：opus 或 pcm，覆盖配置
    #[arg(long)]
    codec: Option<String>,
    /// Opus 码率（bps），覆盖配置
    #[arg(long)]
    bitrate: Option<u32>,
}

fn main() -> Result<()> {
    let args = Args::parse();
    let codec = match args.codec.as_deref() {
        Some(s) => Some(Codec::parse(s).ok_or_else(|| anyhow!("未知编码 '{s}'（可用：opus、pcm）"))?),
        None => None,
    };
    let opts = DaemonOptions {
        config_path: args.config.unwrap_or_else(sender_config_path),
        socket_path: args.socket.unwrap_or_else(daemon_socket_path),
        bind: args.bind,
        port: args.port,
        source: args.source,
        codec,
        bitrate: args.bitrate,
    };
    println!("[krdp-audio-relayd] 启动 (配置: {})", opts.config_path.display());
    run_daemon(opts)
}
