//! Local control protocol between the Linux sender daemon (`krdp-audio-relayd`) and a
//! UI frontend, over a Unix domain socket using newline-delimited JSON.

use crate::config::{daemon_socket_path, SenderConfig};
use crate::sender::DaemonStatus;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::io;
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum IpcRequest {
    Status,
    SetConfig { config: SenderConfig },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpcResponse {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<DaemonStatus>,
}

impl IpcResponse {
    pub fn ok(status: DaemonStatus) -> Self {
        Self {
            ok: true,
            error: None,
            status: Some(status),
        }
    }

    pub fn err(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(message.into()),
            status: None,
        }
    }
}

pub fn to_line<T: Serialize>(value: &T) -> Vec<u8> {
    let mut out = match serde_json::to_vec(value) {
        Ok(v) => v,
        Err(e) => serde_json::to_vec(&IpcResponse::err(format!("JSON 序列化失败: {e}")))
            .unwrap_or_default(),
    };
    out.push(b'\n');
    out
}

pub fn from_line<T: DeserializeOwned>(line: &str) -> Result<T, String> {
    serde_json::from_str(line.trim()).map_err(|e| format!("JSON 解析失败: {e}"))
}

/// Send one request to the daemon and read its response. `socket` defaults to
/// [`daemon_socket_path`].
#[cfg(unix)]
pub fn request(socket: Option<&Path>, req: &IpcRequest) -> io::Result<IpcResponse> {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixStream;
    use std::time::Duration;

    let path = socket
        .map(Path::to_path_buf)
        .unwrap_or_else(daemon_socket_path);
    let mut stream = UnixStream::connect(&path)?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.set_write_timeout(Some(Duration::from_secs(3)))?;
    let mut bytes = serde_json::to_vec(req).map_err(io::Error::other)?;
    bytes.push(b'\n');
    stream.write_all(&bytes)?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    let n = reader.read_line(&mut line)?;
    if n == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "daemon closed the connection without a response",
        ));
    }
    from_line(&line)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(not(unix))]
pub fn request(_socket: Option<&Path>, _req: &IpcRequest) -> io::Result<IpcResponse> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "krdp-audio-relayd 控制接口仅支持 Linux",
    ))
}
