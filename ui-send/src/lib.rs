//! KRdp Audio Relay Sender — NSH (Native Shell) sender configuration GUI (Linux only).
//!
//! This is a separate process from the headless `krdp-audio-relayd` daemon and
//! from the receiver GUI (`krdp-audio-relay-recv-gui`). It talks to the daemon
//! over the local Unix-socket JSON IPC and can start/stop the user service.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use nsh_base::{select, tooltip, SelectEntry, SelectItem};
use nsh_core::desktop::WindowAttributes;
use nsh_core::element::desktop::window as app_window;
use nsh_core::element::input;
use nsh_core::prelude::*;

use krdp_audio_relay_core::config::{
    load_json_or_default, save_json, sender_config_path, ui_config_path, Codec, SenderConfig,
    UiConfig, MAX_BITRATE, MIN_BITRATE,
};
use krdp_audio_relay_core::ipc::{self, IpcRequest};

/// UI set registered with NSH and exposed to TSX as
/// `org.aeroscis.krdpaudio.sender/native`.
#[native_module("org.aeroscis.krdpaudio.sender/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

fn tr(lang: &str, zh: &'static str, en: &'static str) -> &'static str {
    if lang == "en" {
        en
    } else {
        zh
    }
}

fn help_tip(lang: Signal<String>, zh: &'static str, en: &'static str) -> impl IntoElement {
    view()
        .w(px(20.0))
        .h(px(20.0))
        .flex_shrink_0()
        .rounded_full()
        .bg(rgb(0x34343f))
        .items_center()
        .justify_center()
        .child(
            text("?")
                .text_xs()
                .text_color(rgb(0xffffff))
                .whitespace_nowrap(),
        )
        .tooltip(
            tooltip()
                .placement(Placement::Top)
                .rounded_md()
                .bg(rgb(0x2b2b36))
                .w(px(300.0))
                .px_2()
                .py_1()
                .child(
                    text(move || tr(lang.get().as_str(), zh, en))
                        .text_xs()
                        .text_color(rgb(0xe6e6ea))
                        .whitespace_normal(),
                ),
        )
}

fn labeled(
    lang: Signal<String>,
    zh: &'static str,
    en: &'static str,
    help_zh: &'static str,
    help_en: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .gap_1()
        .flex_shrink_0()
        .child(
            view()
                .w_full()
                .min_h(px(24.0))
                .py_1()
                .flex_shrink_0()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    text(move || tr(lang.get().as_str(), zh, en))
                        .text_sm()
                        .text_color(rgb(0xb4b4c2))
                        .whitespace_nowrap()
                        .flex_shrink_0(),
                )
                .child(help_tip(lang, help_zh, help_en)),
        )
        .child(control)
}

fn text_input(value: Signal<String>, placeholder: &'static str) -> impl IntoElement {
    input()
        .value(move || value.get())
        .on_change(move |t: &str| value.set(t.to_owned()))
        .placeholder(placeholder)
        .w_full()
        .rounded(px(6.0))
        .border_1()
        .border_color(rgb(0x34343f))
        .bg(rgb(0x141418))
        .text_color(rgb(0xe6e6ea))
        .placeholder_color(rgb(0x62626f))
        .min_h(px(38.0))
        .flex_shrink_0()
        .px_3()
        .py_2()
        .text_sm()
}

fn btn<F: Fn() + 'static>(
    lang: Signal<String>,
    zh: &'static str,
    en: &'static str,
    primary: bool,
    on_press: F,
) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .justify_center()
        .min_h(px(38.0))
        .px_4()
        .py_2()
        .rounded(px(6.0))
        .bg(if primary { rgb(0x2563eb) } else { rgb(0x34343f) })
        .active(|s| s.opacity(0.7))
        .on_press(on_press)
        .child(
            text(move || tr(lang.get().as_str(), zh, en))
                .text_sm()
                .text_color(rgb(0xffffff))
                .whitespace_nowrap(),
        )
}

fn lang_button(label: &'static str, code: &'static str, lang: Signal<String>) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .justify_center()
        .min_w(px(if code == "en" { 72.0 } else { 56.0 }))
        .min_h(px(30.0))
        .px_4()
        .py_1()
        .rounded(px(4.0))
        .bg(move || {
            if lang.get() == code {
                rgb(0x2563eb)
            } else {
                rgb(0x2a2a33)
            }
        })
        .on_press(move || {
            if lang.get() != code {
                lang.set(code.to_string());
                let _ = save_json(
                    &ui_config_path(),
                    &UiConfig {
                        language: code.to_string(),
                    },
                );
            }
        })
        .child(
            text(label)
                .text_sm()
                .text_color(rgb(0xffffff))
                .whitespace_nowrap(),
        )
}

fn lang_switch(lang: Signal<String>) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .gap_2()
        .child(lang_button("中文", "zh", lang))
        .child(lang_button("English", "en", lang))
}

fn codec_title(value: &str) -> &'static str {
    if value == "pcm" {
        "PCM (s16le)"
    } else {
        "Opus"
    }
}

fn parse_config(
    lang: &str,
    source: &str,
    bind: &str,
    port: &str,
    codec: &str,
    bitrate: &str,
) -> Result<SenderConfig, String> {
    let source = source.trim().to_string();
    if source.is_empty() {
        return Err(tr(lang, "采集源不能为空", "Capture source must not be empty").to_string());
    }
    let bind = bind.trim().to_string();
    if bind.is_empty() {
        return Err(tr(lang, "监听地址不能为空", "Listen address must not be empty").to_string());
    }
    let port: u16 = port
        .trim()
        .parse()
        .ok()
        .filter(|p| *p > 0)
        .ok_or_else(|| tr(lang, "端口无效（1-65535）", "Invalid port (1-65535)").to_string())?;
    let bitrate: u32 = bitrate
        .trim()
        .parse()
        .map_err(|_| tr(lang, "码率必须是整数", "Bitrate must be an integer").to_string())?;
    if bitrate < MIN_BITRATE || bitrate > MAX_BITRATE {
        return Err(format!(
            "{} {}..={}",
            tr(lang, "码率需在范围内：", "Bitrate must be within"),
            MIN_BITRATE,
            MAX_BITRATE
        ));
    }
    let codec = if codec == "pcm" {
        Codec::Pcm
    } else {
        Codec::Opus
    };
    Ok(SenderConfig {
        source,
        bind,
        port,
        codec,
        bitrate,
    })
}

fn trimmed_output(output: &std::process::Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if !stderr.is_empty() {
        stderr
    } else {
        stdout
    }
}

fn unit_installed() -> bool {
    Command::new("systemctl")
        .args(["--user", "cat", "krdp-audio-relayd.service"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn find_daemon_binary() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("KRDP_AUDIO_RELAY_DAEMON") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let direct = dir.join("krdp-audio-relayd");
            if direct.is_file() {
                return Some(direct);
            }
            for ancestor in dir.ancestors() {
                for rel in [
                    "target/debug/krdp-audio-relayd",
                    "target/release/krdp-audio-relayd",
                ] {
                    let candidate = ancestor.join(rel);
                    if candidate.is_file() {
                        return Some(candidate);
                    }
                }
            }
        }
    }
    if let Some(paths) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&paths) {
            let candidate = dir.join("krdp-audio-relayd");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn start_sender() -> Result<(), String> {
    if unit_installed() {
        let out = Command::new("systemctl")
            .args(["--user", "start", "krdp-audio-relayd.service"])
            .output()
            .map_err(|e| format!("systemctl: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        return Err(trimmed_output(&out));
    }
    // Development / not-yet-installed fallback: start a transient user unit.
    let bin = find_daemon_binary().ok_or_else(|| {
        "krdp-audio-relayd not found; run contrib/install-linux.sh to install the user service"
            .to_string()
    })?;
    let out = Command::new("systemd-run")
        .args([
            "--user",
            "--unit=krdp-audio-relayd",
            "--collect",
            &bin.to_string_lossy(),
        ])
        .output()
        .map_err(|e| format!("systemd-run: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(trimmed_output(&out))
    }
}

fn stop_sender() -> Result<(), String> {
    let out = Command::new("systemctl")
        .args(["--user", "stop", "krdp-audio-relayd.service"])
        .output()
        .map_err(|e| format!("systemctl: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(trimmed_output(&out))
    }
}

#[component]
pub fn App() -> impl IntoElement {
    let ui_cfg = load_json_or_default::<UiConfig>(&ui_config_path());
    let lang = signal(ui_cfg.language().to_string());

    let saved = load_json_or_default::<SenderConfig>(&sender_config_path());
    let tx_running = signal(false);
    let tx_loaded = signal(false);
    let tx_source = signal(saved.source.clone());
    let tx_bind = signal(saved.bind.clone());
    let tx_port = signal(saved.port.to_string());
    let tx_codec = signal(match saved.codec {
        Codec::Opus => "opus".to_string(),
        Codec::Pcm => "pcm".to_string(),
    });
    let tx_bitrate = signal(saved.bitrate.to_string());
    let tx_listen_addr = signal(String::new());
    let tx_client = signal(None::<String>);
    let tx_peer_total = signal(None::<u32>);
    let tx_note = signal(String::new());
    let tx_error = signal(String::new());

    set_interval(Duration::from_millis(700), move || {
        match ipc::request(None, &IpcRequest::Status) {
            Ok(resp) if resp.ok => {
                if let Some(st) = resp.status {
                    tx_running.set(true);
                    tx_listen_addr.set(st.listen_addr.clone());
                    tx_client.set(st.client.clone());
                    tx_peer_total.set(st.peer_total_ms);
                    if !tx_loaded.get() {
                        tx_source.set(st.config.source.clone());
                        tx_bind.set(st.config.bind.clone());
                        tx_port.set(st.config.port.to_string());
                        tx_codec.set(match st.config.codec {
                            Codec::Opus => "opus".to_string(),
                            Codec::Pcm => "pcm".to_string(),
                        });
                        tx_bitrate.set(st.config.bitrate.to_string());
                        tx_loaded.set(true);
                    }
                    tx_error.set(st.last_error.unwrap_or_default());
                }
            }
            Ok(resp) => {
                tx_running.set(false);
                tx_loaded.set(false);
                tx_listen_addr.set(String::new());
                tx_client.set(None);
                tx_peer_total.set(None);
                tx_error.set(resp.error.unwrap_or_default());
            }
            Err(_) => {
                tx_running.set(false);
                tx_loaded.set(false);
                tx_listen_addr.set(String::new());
                tx_client.set(None);
                tx_peer_total.set(None);
                tx_error.set(String::new());
            }
        }
    });

    let build_ui = move || {
        let codec_select = select()
            .items(vec![
                SelectItem::new("opus", "Opus"),
                SelectItem::new("pcm", "PCM (s16le)"),
            ])
            .value(move || Some(tx_codec.get().into()))
            .on_change(move |next: &Option<SharedString>| {
                if let Some(v) = next {
                    tx_codec.set(v.to_string());
                }
            })
            .accessibility_label("codec")
            .offset(px(4.0))
            .popup_style(|s| {
                s.p_1()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(0x34343f))
                    .bg(rgb(0x1f1f26))
                    .text_color(rgb(0xe6e6ea))
            })
            .render_item(|item: &SelectEntry| {
                view()
                    .flex_row()
                    .items_center()
                    .px_2()
                    .py_1()
                    .child(
                        text(item.title.clone())
                            .text_sm()
                            .text_color(rgb(0xe6e6ea)),
                    )
            })
            .trigger(
                view()
                    .w_full()
                    .h(px(36.0))
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .rounded(px(6.0))
                    .border_1()
                    .border_color(rgb(0x34343f))
                    .bg(rgb(0x141418))
                    .child(
                        text(move || codec_title(tx_codec.get().as_str()))
                            .text_sm()
                            .text_color(rgb(0xe6e6ea)),
                    )
                    .child(text("▾").text_sm().text_color(rgb(0x9a9aa5))),
            );

        let source_field = labeled(
            lang,
            "采集源（monitor）",
            "Capture source (monitor)",
            "要采集的 PipeWire/PulseAudio monitor，默认 krdp_audio_relay.monitor（发送端虚拟输出设备）。在系统混音器里把要转发的声音路由到该虚拟设备。",
            "PipeWire/PulseAudio monitor to capture. Default: krdp_audio_relay.monitor (the sender's virtual output device). Route the audio you want to forward to that device in your system mixer.",
            text_input(tx_source, "krdp_audio_relay.monitor"),
        );
        let bind_field = labeled(
            lang,
            "监听地址",
            "Listen address",
            "TCP 监听地址。0.0.0.0 允许局域网连接；127.0.0.1 仅本机回环。",
            "TCP listen address. 0.0.0.0 allows LAN connections; 127.0.0.1 is local loopback only.",
            text_input(tx_bind, "0.0.0.0"),
        );
        let port_field = labeled(
            lang,
            "监听端口",
            "Listen port",
            "接收端连接的 TCP 端口，默认 47800。保存后立即重新监听。",
            "TCP port the receiver connects to, default 47800. Rebinds immediately after saving.",
            text_input(tx_port, "47800"),
        );
        let codec_field = labeled(
            lang,
            "编码",
            "Codec",
            "Opus：10 ms 有损压缩，默认 128 kbps，省带宽，适合局域网/Wi-Fi；PCM (s16le)：未压缩 48 kHz 立体声（约 1.5 Mbps），无编码延迟、无损，适合有线局域网。",
            "Opus: 10 ms lossy compression, 128 kbps by default, low bandwidth, good for LAN/Wi-Fi. PCM (s16le): uncompressed 48 kHz stereo (~1.5 Mbps), no codec delay, lossless, good for wired LAN.",
            codec_select,
        );
        let bitrate_field = labeled(
            lang,
            "Opus 码率（bps）",
            "Opus bitrate (bps)",
            "Opus 目标码率，范围 6000–510000 bps，默认 128000。选择 PCM 时忽略此项。",
            "Target Opus bitrate, 6000–510000 bps, default 128000. Ignored when PCM is selected.",
            text_input(tx_bitrate, "128000"),
        );

        let daemon_state = move || {
            if tx_running.get() {
                tr(lang.get().as_str(), "运行中", "Running")
            } else {
                tr(lang.get().as_str(), "未运行", "Stopped")
            }
        };

        let sender_card = view()
            .w_full()
            .flex_shrink_0()
            .gap_3()
            .px_4()
            .py_4()
            .rounded(px(12.0))
            .bg(rgb(0x1f1f26))
            .child(
                view()
                    .w_full()
                    .min_h(px(38.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                text("krdp-audio-relayd")
                                    .text_sm()
                                    .text_color(rgb(0xffffff)),
                            )
                            .child(
                                text(move || daemon_state())
                                    .text_xs()
                                    .whitespace_nowrap()
                                    .text_color(move || {
                                        if tx_running.get() {
                                            rgb(0x34d399)
                                        } else {
                                            rgb(0xfbbf24)
                                        }
                                    }),
                            ),
                    )
                    .child(
                        view()
                            .flex_shrink_0()
                            .justify_center()
                            .min_h(px(38.0))
                            .px_4()
                            .py_2()
                            .rounded(px(6.0))
                            .bg(move || {
                                if tx_running.get() {
                                    rgb(0x34343f)
                                } else {
                                    rgb(0x2563eb)
                                }
                            })
                            .active(|s| s.opacity(0.7))
                            .on_press(move || {
                                if tx_running.get() {
                                    match stop_sender() {
                                        Ok(()) => {
                                            tx_error.set(String::new());
                                            tx_note.set(
                                                tr(
                                                    lang.get().as_str(),
                                                    "正在停止发送端…",
                                                    "Stopping sender…",
                                                )
                                                .to_string(),
                                            );
                                        }
                                        Err(e) => tx_error.set(e),
                                    }
                                } else {
                                    let cfg = match parse_config(
                                        lang.get().as_str(),
                                        &tx_source.get(),
                                        &tx_bind.get(),
                                        &tx_port.get(),
                                        &tx_codec.get(),
                                        &tx_bitrate.get(),
                                    ) {
                                        Ok(c) => c,
                                        Err(e) => {
                                            tx_error.set(e);
                                            return;
                                        }
                                    };
                                    if let Err(e) = save_json(&sender_config_path(), &cfg) {
                                        tx_error.set(e.to_string());
                                        return;
                                    }
                                    match start_sender() {
                                        Ok(()) => {
                                            tx_error.set(String::new());
                                            tx_note.set(
                                                tr(
                                                    lang.get().as_str(),
                                                    "正在启动发送端…",
                                                    "Starting sender…",
                                                )
                                                .to_string(),
                                            );
                                        }
                                        Err(e) => tx_error.set(e),
                                    }
                                }
                            })
                            .child(
                                text(move || {
                                    if tx_running.get() {
                                        tr(lang.get().as_str(), "停止发送端", "Stop sender")
                                    } else {
                                        tr(lang.get().as_str(), "启动发送端", "Start sender")
                                    }
                                })
                                .text_sm()
                                .text_color(rgb(0xffffff))
                                .whitespace_nowrap(),
                            ),
                    ),
            )
            .child(source_field)
            .child(
                view()
                    .w_full()
                    .min_h(px(68.0))
                    .flex_shrink_0()
                    .flex_row()
                    .gap_3()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(68.0))
                            .flex_shrink_0()
                            .child(bind_field),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(68.0))
                            .flex_shrink_0()
                            .child(port_field),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .min_h(px(68.0))
                    .flex_shrink_0()
                    .flex_row()
                    .gap_3()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(68.0))
                            .flex_shrink_0()
                            .child(codec_field),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(68.0))
                            .flex_shrink_0()
                            .child(bitrate_field),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .min_h(px(38.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .child(view().flex_1())
                    .child(btn(lang, "保存并应用", "Save & apply", true, move || {
                        let cfg = match parse_config(
                            lang.get().as_str(),
                            &tx_source.get(),
                            &tx_bind.get(),
                            &tx_port.get(),
                            &tx_codec.get(),
                            &tx_bitrate.get(),
                        ) {
                            Ok(c) => c,
                            Err(e) => {
                                tx_error.set(e);
                                tx_note.set(String::new());
                                return;
                            }
                        };
                        if tx_running.get() {
                            match ipc::request(
                                None,
                                &IpcRequest::SetConfig {
                                    config: cfg.clone(),
                                },
                            ) {
                                Ok(resp) if resp.ok => {
                                    tx_error.set(String::new());
                                    tx_note.set(
                                        tr(lang.get().as_str(), "已保存并应用", "Saved and applied")
                                            .to_string(),
                                    );
                                }
                                Ok(resp) => {
                                    tx_note.set(String::new());
                                    tx_error.set(resp.error.unwrap_or_else(|| {
                                        tr(lang.get().as_str(), "保存失败", "Save failed")
                                            .to_string()
                                    }));
                                }
                                Err(e) => match save_json(&sender_config_path(), &cfg) {
                                    Ok(()) => {
                                        tx_error.set(String::new());
                                        tx_note.set(format!(
                                            "{}: {e}",
                                            tr(
                                                lang.get().as_str(),
                                                "daemon 未响应，配置已写入文件，启动后生效",
                                                "Daemon unavailable; config saved to file and applies after start"
                                            )
                                        ));
                                    }
                                    Err(e2) => tx_error.set(e2.to_string()),
                                },
                            }
                        } else {
                            match save_json(&sender_config_path(), &cfg) {
                                Ok(()) => {
                                    tx_error.set(String::new());
                                    tx_note.set(
                                        tr(
                                            lang.get().as_str(),
                                            "配置已保存（daemon 未运行，启动后生效）",
                                            "Saved (daemon is not running; applies when started)",
                                        )
                                        .to_string(),
                                    );
                                }
                                Err(e) => tx_error.set(e.to_string()),
                            }
                        }
                    })),
            )
            .child(
                view()
                    .w_full()
                    .min_h(px(20.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || tr(lang.get().as_str(), "监听地址", "Listen address"))
                            .text_xs()
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .text_color(rgb(0x8a8a98)),
                    )
                    .child(
                        text(move || {
                            if tx_running.get() {
                                tx_listen_addr.get()
                            } else {
                                "—".to_string()
                            }
                        })
                        .text_xs()
                        .whitespace_nowrap()
                        .text_color(rgb(0xe6e6ea)),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .min_h(px(20.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || tr(lang.get().as_str(), "接收端", "Receiver"))
                            .text_xs()
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .text_color(rgb(0x8a8a98)),
                    )
                    .child(
                        text(move || match tx_client.get() {
                            Some(client) => format!(
                                "{} {}",
                                tr(lang.get().as_str(), "已连接", "Connected"),
                                client
                            ),
                            None => {
                                if tx_running.get() {
                                    tr(
                                        lang.get().as_str(),
                                        "等待接收端连接",
                                        "Waiting for receiver",
                                    )
                                    .to_string()
                                } else {
                                    "—".to_string()
                                }
                            }
                        })
                        .text_xs()
                        .whitespace_nowrap()
                        .text_color(rgb(0xe6e6ea)),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .min_h(px(20.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || tr(lang.get().as_str(), "延迟（接收端）", "Latency (receiver)"))
                            .text_xs()
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .text_color(rgb(0x8a8a98)),
                    )
                    .child(
                        text(move || match tx_peer_total.get() {
                            Some(ms) => format!("{ms} ms"),
                            None => "—".to_string(),
                        })
                        .text_xs()
                        .whitespace_nowrap()
                        .text_color(rgb(0xe6e6ea)),
                    ),
            )
            .child(
                text(move || tx_note.get())
                    .text_xs()
                    .flex_shrink_0()
                    .text_color(rgb(0x34d399)),
            )
            .child(
                text(move || tx_error.get())
                    .text_xs()
                    .flex_shrink_0()
                    .text_color(rgb(0xf87171)),
            );

        view()
            .flex_1()
            .w_full()
            .bg(rgb(0x141418))
            .text_color(rgb(0xe6e6ea))
            .child(
                view()
                    .flex_1()
                    .w_full()
                    .gap_4()
                    .px_5()
                    .py_4()
                    .child(
                        view()
                            .w_full()
                            .flex_shrink_0()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                view()
                                    .flex_1()
                                    .min_w(px(0.0))
                                    .gap_1()
                                    .child(
                                        text(move || {
                                            format!(
                                                "KRdp Audio Relay · {}",
                                                tr(lang.get().as_str(), "发送端", "Sender")
                                            )
                                        })
                                        .text_xl()
                                        .whitespace_nowrap()
                                        .text_color(rgb(0xffffff)),
                                    )
                                    .child(
                                        text(move || {
                                            tr(
                                                lang.get().as_str(),
                                                "发送端配置 · 通过本地 Unix socket 控制 krdp-audio-relayd",
                                                "Sender configuration · controls krdp-audio-relayd over a local Unix socket",
                                            )
                                        })
                                        .text_xs()
                                        .text_color(rgb(0x8a8a98)),
                                    ),
                            )
                            .child(lang_switch(lang)),
                    )
                    .child(sender_card)
                    .child(
                        text(move || {
                            tr(
                                lang.get().as_str(),
                                "提示：在系统混音器里把要转发的声音路由到虚拟输出设备「KRdp Audio Relay (Remote)」。带 ? 的设置项可悬停查看说明。",
                                "Tip: route the audio you want to forward to the virtual output device \"KRdp Audio Relay (Remote)\" in your system mixer. Hover over ? for a description of a setting.",
                            )
                        })
                        .text_xs()
                        .flex_shrink_0()
                        .text_color(rgb(0x7a7a88)),
                    ),
            )
    };

    // Rebuild the whole UI tree when the language changes so NSH 0.9 measures
    // every label/button from scratch with the new strings (in-place reactive
    // text changes on Linux can keep stale flex-height/width metrics and clip
    // text).
    let content = move || {
        let zh_ui = build_ui.clone();
        let en_ui = build_ui.clone();
        when(move || lang.get() != "en", move || zh_ui())
            .otherwise(move || en_ui())
    };

    // The layout is designed for 660×660; prevent the compositor from letting
    // the user shrink it smaller (which clips labels/footer). It can still be
    // enlarged freely.
    let mut attrs = WindowAttributes::default();
    attrs.min_size = Some(Some(size(px(660.0), px(660.0))));

    app_window()
        .id("main")
        .title(move || {
            format!(
                "KRdp Audio Relay · {}",
                tr(lang.get().as_str(), "发送端", "Sender")
            )
        })
        .attributes(attrs)
        .content(content)
}
