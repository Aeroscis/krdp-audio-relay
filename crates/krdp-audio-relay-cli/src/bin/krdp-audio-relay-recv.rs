//! `krdp-audio-relay-recv` — headless receiver (useful for Linux loopback tests and as a
//! tray-less fallback; the NSH GUI app uses the same core receiver engine).

use anyhow::Result;
use clap::Parser;
use krdp_audio_relay_core::{ReceiverConfig, ReceiverHandle};
use std::path::PathBuf;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Parser, Debug)]
#[command(name = "krdp-audio-relay-recv", version, about = "KRdp Audio Relay 接收端（命令行）")]
struct Args {
    /// 发送端地址
    #[arg(long, default_value = "127.0.0.1")]
    host: String,
    /// 发送端端口
    #[arg(long, default_value_t = 47800)]
    port: u16,
    /// 输出设备（Linux 为 PipeWire/PulseAudio sink 名；省略为默认输出）
    #[arg(long)]
    output: Option<String>,
    /// 预填充缓冲（毫秒）
    #[arg(long, default_value_t = 40)]
    buffer_ms: u32,
    /// 运行多少秒后退出（省略则一直运行）
    #[arg(long)]
    duration: Option<u64>,
    /// 调试：把解码后的音频同时写入 WAV 文件
    #[arg(long)]
    wav: Option<PathBuf>,
    /// 状态打印间隔（秒）
    #[arg(long, default_value_t = 1)]
    stats_interval: u64,
}

fn print_status(prefix: &str, s: &krdp_audio_relay_core::ReceiverStatus) {
    let est = s.queued_ms as f64 + s.device_latency_ms;
    println!(
        "{prefix} connected={} server={} output={} codec={} recv={} decoded={} played={} dropped={} underruns={} slips={} queue={}ms peak={}ms max_gap={}ms late={} dev_latency={:.1}ms est_playout_latency={:.1}ms last_error={:?}",
        s.connected,
        s.server,
        s.output,
        if s.codec.is_empty() { "-" } else { &s.codec },
        s.frames_received,
        s.frames_decoded,
        s.played_frames,
        s.dropped_frames,
        s.underruns,
        s.slips,
        s.queued_ms,
        s.peak_queued_ms,
        s.max_arrival_gap_ms,
        s.late_frames,
        s.device_latency_ms,
        est,
        s.last_error
    );
}

fn main() -> Result<()> {
    let args = Args::parse();
    let config = ReceiverConfig {
        host: args.host,
        port: args.port,
        output: args.output,
        buffer_ms: args.buffer_ms,
        record_wav: args.wav,
    };
    config.validate().map_err(|e| anyhow::anyhow!(e))?;
    let mut handle = ReceiverHandle::start(config);
    let started = Instant::now();
    let mut last_print = Instant::now() - Duration::from_secs(args.stats_interval);
    loop {
        if let Some(d) = args.duration {
            if started.elapsed() >= Duration::from_secs(d) {
                break;
            }
        }
        thread::sleep(Duration::from_millis(100));
        if last_print.elapsed() >= Duration::from_secs(args.stats_interval.max(1)) {
            last_print = Instant::now();
            print_status("[recv]", &handle.snapshot());
        }
    }
    print_status("[recv final]", &handle.snapshot());
    handle.stop();
    Ok(())
}
