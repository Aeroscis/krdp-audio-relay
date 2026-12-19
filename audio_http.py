#!/usr/bin/env python3
"""Stream the PipeWire/PulseAudio default sink monitor (all playback audio) over HTTP.

Used because KDE KRdp (the RDP server on this machine) has no audio-redirection support.
Open http://<host>:<port>/<token>/ in a browser on the client; requires no client software.
"""
import http.server
import os
import subprocess
import sys
import urllib.parse

BIND = os.environ.get("AUDIO_BIND", "192.168.1.100")
PORT = int(os.environ.get("AUDIO_PORT", "8765"))
TOKEN = os.environ.get("AUDIO_TOKEN", "")
if not TOKEN:
    sys.exit("AUDIO_TOKEN is required")

RUNTIME = os.environ.get("XDG_RUNTIME_DIR", "/run/user/1000")
PULSE_SERVER = os.environ.get("PULSE_SERVER", f"unix:{RUNTIME}/pulse/native")
ENV = dict(os.environ)
ENV["XDG_RUNTIME_DIR"] = RUNTIME
ENV["PULSE_SERVER"] = PULSE_SERVER

BASE = f"/{TOKEN}"


def default_monitor() -> str:
    try:
        sink = subprocess.check_output(
            ["pactl", "get-default-sink"], env=ENV, text=True, timeout=5
        ).strip()
    except Exception:
        sink = ""
    return f"{sink}.monitor" if sink else "auto_null.monitor"


def ffmpeg_cmd(monitor: str, fmt: str) -> list[str]:
    cmd = [
        "ffmpeg", "-hide_banner", "-loglevel", "error", "-nostdin",
        "-f", "pulse", "-server", PULSE_SERVER, "-i", monitor,
        "-vn", "-ac", "2",
    ]
    if fmt == "ogg":
        cmd += [
            "-ar", "48000", "-c:a", "libopus", "-b:a", "96k",
            "-application", "lowdelay", "-frame_duration", "20",
            "-page_duration", "100000", "-f", "ogg", "-",
        ]
    else:
        cmd += [
            "-ar", "44100", "-c:a", "libmp3lame", "-b:a", "128k",
            "-write_xing", "0", "-id3v2_version", "0", "-f", "mp3", "-",
        ]
    return cmd


PAGE = """<!doctype html>
<html lang="zh"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>远程机器声音</title>
<style>
 body{font-family:system-ui,sans-serif;background:#111;color:#eee;display:flex;
      min-height:100vh;align-items:center;justify-content:center;margin:0}
 .box{text-align:center;max-width:640px;padding:24px}
 audio{width:100%;margin:16px 0}
 a{color:#8cf}
 small{color:#888}
</style></head>
<body><div class="box">
<h2>远程机器声音</h2>
<p>这是 192.168.1.100 上正在播放的声音（实时流）。</p>
<audio controls autoplay preload="none" src="__BASE__/stream.ogg"></audio>
<p><small>如果没有自动播放，点一下播放按钮。备选：
<a href="__BASE__/stream.mp3">MP3 流</a> ·
<a href="__BASE__/stream.ogg">Ogg Opus 流</a></small></p>
</div></body></html>
""".replace("__BASE__", BASE)


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, fmt, *args):
        sys.stderr.write("%s - %s\n" % (self.address_string(), fmt % args))

    def do_GET(self):
        path = urllib.parse.urlsplit(self.path).path
        if path in (BASE, BASE + "/"):
            body = PAGE.encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)
        elif path == BASE + "/stream.ogg":
            self.stream("ogg", "audio/ogg")
        elif path == BASE + "/stream.mp3":
            self.stream("mp3", "audio/mpeg")
        elif path == "/healthz":
            body = b"ok\n"
            self.send_response(200)
            self.send_header("Content-Type", "text/plain")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        else:
            self.send_error(404)

    def stream(self, fmt: str, ctype: str):
        monitor = default_monitor()
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.send_header("Cache-Control", "no-store")
        self.send_header("Connection", "close")
        self.end_headers()
        self.close_connection = True
        proc = subprocess.Popen(
            ffmpeg_cmd(monitor, fmt),
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            env=ENV,
            bufsize=0,
        )
        try:
            while True:
                data = os.read(proc.stdout.fileno(), 8192)
                if not data:
                    break
                self.wfile.write(data)
                self.wfile.flush()
        except (BrokenPipeError, ConnectionResetError, OSError):
            pass
        finally:
            try:
                proc.terminate()
                proc.wait(timeout=2)
            except Exception:
                proc.kill()


class Server(http.server.ThreadingHTTPServer):
    allow_reuse_address = True
    daemon_threads = True


if __name__ == "__main__":
    srv = Server((BIND, PORT), Handler)
    print(f"audio-http listening on http://{BIND}:{PORT}{BASE}/", flush=True)
    srv.serve_forever()
