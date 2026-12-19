//! Linux sender daemon: listens on TCP, captures a PipeWire/PulseAudio monitor
//! source, encodes frames and streams them to the (single) connected receiver.
//! Also serves a local Unix-socket JSON control interface for a UI frontend.

use crate::config::{save_json, SenderConfig};
use crate::ipc::{from_line, to_line, IpcRequest, IpcResponse};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DaemonStatus {
    pub listening: bool,
    pub listen_addr: String,
    pub client: Option<String>,
    pub clients_total: u64,
    pub frames_sent: u64,
    pub bytes_sent: u64,
    /// Latest playback latency reported by the connected receiver (ms).
    pub peer_total_ms: Option<u32>,
    pub peer_queue_ms: Option<u32>,
    pub peer_device_ms: Option<u32>,
    pub last_error: Option<String>,
    pub config: SenderConfig,
}

impl Default for DaemonStatus {
    fn default() -> Self {
        Self {
            listening: false,
            listen_addr: String::new(),
            client: None,
            clients_total: 0,
            frames_sent: 0,
            bytes_sent: 0,
            peer_total_ms: None,
            peer_queue_ms: None,
            peer_device_ms: None,
            last_error: None,
            config: SenderConfig::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DaemonOptions {
    pub config_path: PathBuf,
    pub socket_path: PathBuf,
    pub bind: Option<String>,
    pub port: Option<u16>,
    pub source: Option<String>,
    pub codec: Option<crate::config::Codec>,
    pub bitrate: Option<u32>,
}

struct Inner {
    config: SenderConfig,
    status: DaemonStatus,
    generation: u64,
}

struct Shared {
    inner: Mutex<Inner>,
    active: AtomicBool,
    stop: AtomicBool,
}

impl Shared {
    fn new(config: SenderConfig) -> Self {
        let status = DaemonStatus {
            config: config.clone(),
            ..Default::default()
        };
        Self {
            inner: Mutex::new(Inner {
                config,
                status,
                generation: 0,
            }),
            active: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        }
    }

    fn status_snapshot(&self) -> DaemonStatus {
        let inner = self.inner.lock().unwrap();
        let mut st = inner.status.clone();
        st.config = inner.config.clone();
        st
    }
}

#[cfg(target_os = "linux")]
pub fn run_daemon(opts: DaemonOptions) -> anyhow::Result<()> {
    use crate::config::load_json_or_default;
    use crate::{codec::AudioEncoder, pulse};
    use anyhow::{Context, Result};
    use std::io::{BufRead, BufReader, Write};
    use std::net::{Shutdown, TcpListener, TcpStream};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::UnixListener;
    use std::thread;

    let mut config: SenderConfig = load_json_or_default(&opts.config_path);
    if let Some(v) = &opts.bind {
        config.bind = v.clone();
    }
    if let Some(v) = opts.port {
        config.port = v;
    }
    if let Some(v) = &opts.source {
        config.source = v.clone();
    }
    if let Some(v) = opts.codec {
        config.codec = v;
    }
    if let Some(v) = opts.bitrate {
        config.bitrate = v;
    }
    config
        .validate()
        .map_err(|e| anyhow::anyhow!("配置无效: {e}"))?;

    let shared = Arc::new(Shared::new(config.clone()));
    let config_path = opts.config_path.clone();
    let socket_path = opts.socket_path.clone();

    // Refuse to start when another daemon already owns the TCP port. Do this
    // before touching the control socket: a duplicate launch (for example a
    // second click on a launcher button) must never unlink a running daemon's
    // socket and leave its GUI stuck at "not running".
    match TcpListener::bind((config.bind.as_str(), config.port)) {
        Ok(listener) => drop(listener),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            anyhow::bail!(
                "监听 {}:{} 失败: {e}（端口已被占用，可能已有 krdp-audio-relayd 在运行）",
                config.bind,
                config.port
            );
        }
        Err(e) => {
            return Err(e).with_context(|| format!("监听 {}:{} 失败", config.bind, config.port));
        }
    }
    // Never remove or take over a control socket that still answers.
    if std::os::unix::net::UnixStream::connect(&socket_path).is_ok() {
        anyhow::bail!(
            "krdp-audio-relayd 已在运行（控制 socket {} 可连接）",
            socket_path.display()
        );
    }

    // Control socket for the UI frontend.
    let _ = std::fs::remove_file(&socket_path);
    if let Some(parent) = socket_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let unix_listener = UnixListener::bind(&socket_path)
        .with_context(|| format!("绑定控制 socket {} 失败", socket_path.display()))?;
    let _ = std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600));

    {
        let shared = shared.clone();
        let config_path = config_path.clone();
        thread::spawn(move || {
            for stream in unix_listener.incoming() {
                let mut stream = match stream {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("[krdp-audio-relayd] 控制 socket accept 失败: {e}");
                        continue;
                    }
                };
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                let request = {
                    let mut reader = BufReader::new(&stream);
                    let mut line = String::new();
                    match reader.read_line(&mut line) {
                        Ok(0) => Err("客户端未发送请求".to_string()),
                        Ok(_) => from_line::<IpcRequest>(&line),
                        Err(e) => Err(format!("读取请求失败: {e}")),
                    }
                };
                let response = match request {
                    Ok(req) => handle_ipc(req, &shared, &config_path),
                    Err(e) => IpcResponse::err(e),
                };
                let _ = stream.write_all(&to_line(&response));
                let _ = stream.flush();
            }
        });
    }

    fn handle_ipc(req: IpcRequest, shared: &Arc<Shared>, config_path: &std::path::Path) -> IpcResponse {
        match req {
            IpcRequest::Status => IpcResponse::ok(shared.status_snapshot()),
            IpcRequest::SetConfig { config: new_config } => {
                if let Err(e) = new_config.validate() {
                    return IpcResponse::err(e);
                }
                {
                    let mut inner = shared.inner.lock().unwrap();
                    inner.config = new_config.clone();
                    inner.status.config = new_config.clone();
                    inner.generation += 1;
                }
                if let Err(e) = save_json(config_path, &new_config) {
                    let msg = format!("保存配置失败: {e}");
                    shared.inner.lock().unwrap().status.last_error = Some(msg.clone());
                    return IpcResponse::err(msg);
                }
                println!(
                    "[krdp-audio-relayd] 配置已更新: source={} bind={} port={} codec={} bitrate={}",
                    new_config.source,
                    new_config.bind,
                    new_config.port,
                    new_config.codec.label(),
                    new_config.bitrate
                );
                IpcResponse::ok(shared.status_snapshot())
            }
        }
    }

    fn handle_client(
        mut stream: TcpStream,
        peer: std::net::SocketAddr,
        config: &SenderConfig,
        shared: &Arc<Shared>,
    ) -> Result<()> {
        use crate::protocol::{
            try_parse_frame, Frame, Hello, PeerStats, FRAME_PCM_BYTES, FRAME_SAMPLES, HEADER_LEN,
            KIND_AUDIO, KIND_HELLO, KIND_STATS,
        };
        use std::io::Read;
        use std::sync::atomic::AtomicBool;

        stream.set_nodelay(true).ok();
        let mut encoder = AudioEncoder::new(config.codec, config.bitrate)?;
        let capture = pulse::Capture::open(&config.source).with_context(|| {
            format!(
                "采集源 '{}' 不可用。请确认虚拟 sink 已启用，或在界面里改采集源",
                config.source
            )
        })?;

        let hello = Hello::new(config.bitrate);
        if let Err(e) = Frame::new(
            KIND_HELLO,
            config.codec.id(),
            0,
            0,
            hello.to_bytes(),
        )
        .write_to(&mut stream)
        {
            eprintln!("[krdp-audio-relayd] 发送 HELLO 失败: {e}");
            return Ok(());
        }

        // Playback-latency feedback from the receiver arrives on the same TCP
        // connection; read it on a cloned handle so the writer never blocks.
        let stats_stream = stream.try_clone().context("克隆接收端连接失败")?;
        let reader_stop = Arc::new(AtomicBool::new(false));
        let reader_stop_reader = reader_stop.clone();
        let shared_reader = shared.clone();
        let reader = thread::spawn(move || {
            let mut stats_stream = stats_stream;
            let _ = stats_stream.set_read_timeout(Some(Duration::from_millis(200)));
            let mut buf: Vec<u8> = Vec::new();
            let mut tmp = [0u8; 256];
            while !reader_stop_reader.load(Ordering::Relaxed) {
                match stats_stream.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => {
                        buf.extend_from_slice(&tmp[..n]);
                        loop {
                            match try_parse_frame(&mut buf) {
                                Ok(Some(frame)) => {
                                    if frame.kind == KIND_STATS {
                                        if let Some(stats) = PeerStats::from_bytes(&frame.payload) {
                                            let mut inner = shared_reader.inner.lock().unwrap();
                                            inner.status.peer_total_ms = Some(stats.total_ms);
                                            inner.status.peer_queue_ms = Some(stats.queue_ms);
                                            inner.status.peer_device_ms = Some(stats.device_ms);
                                        }
                                    }
                                }
                                Ok(None) => break,
                                Err(_) => return,
                            }
                        }
                    }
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
                    Err(_) => break,
                }
            }
        });

        let mut seq: u32 = 0;
        let mut timestamp: u64 = 0;
        let mut buf = [0u8; FRAME_PCM_BYTES];
        let mut outcome: Result<()> = Ok(());
        loop {
            if shared.stop.load(Ordering::Relaxed) {
                break;
            }
            if let Err(e) = capture
                .read_frame(&mut buf)
                .with_context(|| format!("采集源 '{}' 读取失败", config.source))
            {
                outcome = Err(e);
                break;
            }
            let payload = match encoder.encode(&buf).context("编码音频帧失败") {
                Ok(payload) => payload,
                Err(e) => {
                    outcome = Err(e);
                    break;
                }
            };
            let frame = Frame::new(KIND_AUDIO, config.codec.id(), seq, timestamp, payload);
            if let Err(e) = frame.write_to(&mut stream) {
                println!("[krdp-audio-relayd] 接收端 {peer} 写入失败（可能已断开）: {e}");
                break;
            }
            {
                let mut inner = shared.inner.lock().unwrap();
                inner.status.frames_sent += 1;
                inner.status.bytes_sent += (HEADER_LEN + frame.payload.len()) as u64;
            }
            seq = seq.wrapping_add(1);
            timestamp = timestamp.wrapping_add(FRAME_SAMPLES as u64);
        }
        reader_stop.store(true, Ordering::Relaxed);
        let _ = reader.join();
        outcome
    }

    let mut listener: Option<TcpListener> = None;
    let mut bound_generation: Option<u64> = None;

    loop {
        if shared.stop.load(Ordering::Relaxed) {
            break;
        }
        let (config, generation) = {
            let inner = shared.inner.lock().unwrap();
            (inner.config.clone(), inner.generation)
        };
        if bound_generation != Some(generation) {
            bound_generation = Some(generation);
            listener = None;
            match TcpListener::bind((config.bind.as_str(), config.port)) {
                Ok(l) => {
                    let _ = l.set_nonblocking(true);
                    let addr = l
                        .local_addr()
                        .map(|a| a.to_string())
                        .unwrap_or_else(|_| format!("{}:{}", config.bind, config.port));
                    {
                        let mut inner = shared.inner.lock().unwrap();
                        inner.status.listening = true;
                        inner.status.listen_addr = addr.clone();
                        inner.status.last_error = None;
                    }
                    println!(
                        "[krdp-audio-relayd] 正在监听 {addr} (采集源: {}, 编码: {})",
                        config.source,
                        config.codec.label()
                    );
                    listener = Some(l);
                }
                Err(e) => {
                    let msg = format!("监听 {}:{} 失败: {e}", config.bind, config.port);
                    eprintln!("[krdp-audio-relayd] {msg}");
                    let mut inner = shared.inner.lock().unwrap();
                    inner.status.listening = false;
                    inner.status.listen_addr = format!("{}:{}", config.bind, config.port);
                    inner.status.last_error = Some(msg);
                }
            }
        }

        let Some(l) = listener.as_ref() else {
            thread::sleep(Duration::from_millis(300));
            continue;
        };

        match l.accept() {
            Ok((stream, peer)) => {
                if shared.active.swap(true, Ordering::SeqCst) {
                    println!("[krdp-audio-relayd] 已有一个接收端，拒绝新连接 {peer}");
                    let _ = stream.shutdown(Shutdown::Both);
                    continue;
                }
                {
                    let mut inner = shared.inner.lock().unwrap();
                    inner.status.client = Some(peer.to_string());
                    inner.status.clients_total += 1;
                    inner.status.frames_sent = 0;
                    inner.status.bytes_sent = 0;
                    inner.status.peer_total_ms = None;
                    inner.status.peer_queue_ms = None;
                    inner.status.peer_device_ms = None;
                    inner.status.last_error = None;
                }
                println!("[krdp-audio-relayd] 接收端已连接: {peer}");
                let shared2 = shared.clone();
                let config_snapshot = config.clone();
                thread::spawn(move || {
                    let outcome = handle_client(stream, peer, &config_snapshot, &shared2);
                    {
                        let mut inner = shared2.inner.lock().unwrap();
                        inner.status.client = None;
                        inner.status.peer_total_ms = None;
                        inner.status.peer_queue_ms = None;
                        inner.status.peer_device_ms = None;
                        if let Err(e) = outcome {
                            let msg = format!("{e:#}");
                            eprintln!("[krdp-audio-relayd] 会话结束: {msg}");
                            inner.status.last_error = Some(msg);
                        }
                    }
                    shared2.active.store(false, Ordering::SeqCst);
                    println!("[krdp-audio-relayd] 接收端已断开: {peer}");
                });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(10));
            }
            Err(e) => {
                eprintln!("[krdp-audio-relayd] accept 失败: {e}");
                thread::sleep(Duration::from_millis(100));
            }
        }
    }

    let _ = std::fs::remove_file(&socket_path);
    Ok(())
}

#[cfg(not(target_os = "linux"))]
pub fn run_daemon(_opts: DaemonOptions) -> anyhow::Result<()> {
    anyhow::bail!("krdp-audio-relayd 仅支持 Linux（采集端需要 PipeWire/PulseAudio）")
}
