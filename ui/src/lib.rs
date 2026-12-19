//! KRdp Audio Relay — NSH (Native Shell) tray/window frontend.
//!
//! Runs on Linux (receiver + optional control UI for the `krdp-audio-relayd` daemon)
//! and on Windows (receiver + tray). The audio engine lives in `krdp-audio-relay-core`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use nsh_core::desktop::{QuitMode, WindowAttributes};
use nsh_core::element::input;
use nsh_core::element::desktop::{
    main_window, quit, set_quit_mode, set_tray, tray, window as app_window, MenuItem,
};
use nsh_core::prelude::*;

use krdp_audio_relay_core::config::{
    load_json_or_default, receiver_config_path, save_json, Codec, ReceiverConfig, SenderConfig,
};
use krdp_audio_relay_core::{ReceiverHandle, ReceiverStatus};

// Embedded as a data URI: NSH's Linux tray loader does not resolve `asset:`
// paths, while `data:` sources work on every desktop backend.
const TRAY_ICON: &str = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCA2NCA2NCIgd2lkdGg9IjY0IiBoZWlnaHQ9IjY0Ij4KICA8cmVjdCB4PSI0IiB5PSI0IiB3aWR0aD0iNTYiIGhlaWdodD0iNTYiIHJ4PSIxNCIgZmlsbD0iIzI1NjNlYiIvPgogIDxwYXRoIGQ9Ik0xNiAyNmg4bDEwLTh2MjhsLTEwLThoLTh6IiBmaWxsPSIjZmZmZmZmIi8+CiAgPHBhdGggZD0iTTQwIDI0YzQgNCA0IDEyIDAgMTZNNDUgMTljNyA3IDcgMTkgMCAyNiIgZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmZmZmIiBzdHJva2Utd2lkdGg9IjMuNSIgc3Ryb2tlLWxpbmVjYXA9InJvdW5kIi8+Cjwvc3ZnPgo=";

/// UI set registered with NSH and exposed to TSX as `org.aeroscis.krdpaudio/native`.
#[native_module("org.aeroscis.krdpaudio/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

fn field(label: &'static str, value: Signal<String>, placeholder: &'static str) -> impl IntoElement {
    view()
        .w_full()
        .gap_1()
        .child(text(label).text_xs().text_color(rgb(0x9a9aa5)))
        .child(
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
                .px_3()
                .py_2()
                .text_sm(),
        )
}

fn btn<F: Fn() + 'static>(label: &'static str, primary: bool, on_press: F) -> impl IntoElement {
    view()
        .px_4()
        .py_2()
        .rounded(px(6.0))
        .bg(if primary { rgb(0x2563eb) } else { rgb(0x34343f) })
        .active(|s| s.opacity(0.7))
        .on_press(on_press)
        .child(text(label).text_sm().text_color(rgb(0xffffff)))
}

#[component]
pub fn App() -> impl IntoElement {
    // Stay alive in the tray when the window is closed.
    set_quit_mode(QuitMode::Explicit);
    let shown = signal(true);

    // ------------------------------------------------------------------
    // Receiver state
    // ------------------------------------------------------------------
    let initial_rx = load_json_or_default::<ReceiverConfig>(&receiver_config_path());
    let rx_buffer_ms = initial_rx.buffer_ms;
    let rx_host = signal(initial_rx.host.clone());
    let rx_port = signal(initial_rx.port.to_string());
    let rx_output = signal(initial_rx.output.clone().unwrap_or_default());
    let rx_running = signal(false);
    let rx_connected = signal(false);
    let rx_status = signal("未连接".to_string());
    let rx_stats = signal(String::new());
    let rx_error = signal(String::new());
    let rx_handle: Rc<RefCell<Option<ReceiverHandle>>> = Rc::new(RefCell::new(None));

    {
        let rx_handle = rx_handle.clone();
        set_interval(Duration::from_millis(300), move || {
            let snap: Option<ReceiverStatus> = rx_handle.borrow().as_ref().map(|h| h.snapshot());
            let Some(s) = snap else {
                return;
            };
            rx_connected.set(s.connected);
            if s.connected {
                rx_status.set(if s.codec.is_empty() {
                    "已连接".to_string()
                } else {
                    format!("已连接 · {}", s.codec)
                });
            } else {
                rx_status.set("未连接（重试中…）".to_string());
            }
            let est = s.queued_ms as f64 + s.device_latency_ms;
            rx_stats.set(format!(
                "收 {} 帧 · 队列 {} ms · 设备 {:.1} ms · 估延迟 {:.1} ms · 丢 {} · 欠载 {}",
                s.frames_received,
                s.queued_ms,
                s.device_latency_ms,
                est,
                s.dropped_frames,
                s.underruns
            ));
            rx_error.set(s.last_error.unwrap_or_default());
        });
    }

    // ------------------------------------------------------------------
    // Sender daemon state / control (Linux only)
    // ------------------------------------------------------------------
    #[cfg(target_os = "linux")]
    let tx_running = signal(false);
    #[cfg(target_os = "linux")]
    let tx_loaded = signal(false);
    #[cfg(target_os = "linux")]
    let tx_source = signal(String::new());
    #[cfg(target_os = "linux")]
    let tx_port = signal(String::new());
    #[cfg(target_os = "linux")]
    let tx_bind = signal(String::from("0.0.0.0"));
    #[cfg(target_os = "linux")]
    let tx_codec = signal(String::from("opus"));
    #[cfg(target_os = "linux")]
    let tx_bitrate = signal(128_000u32);
    #[cfg(target_os = "linux")]
    let tx_status = signal(String::new());
    #[cfg(target_os = "linux")]
    let tx_error = signal(String::new());

    #[cfg(target_os = "linux")]
    {
        set_interval(Duration::from_millis(700), move || {
            match krdp_audio_relay_core::ipc::request(
                None,
                &krdp_audio_relay_core::ipc::IpcRequest::Status,
            ) {
                Ok(resp) if resp.ok => {
                    if let Some(st) = resp.status {
                        tx_running.set(true);
                        if !tx_loaded.get() {
                            tx_source.set(st.config.source.clone());
                            tx_port.set(st.config.port.to_string());
                            tx_bind.set(st.config.bind.clone());
                            tx_codec.set(match st.config.codec {
                                Codec::Opus => "opus".to_string(),
                                Codec::Pcm => "pcm".to_string(),
                            });
                            tx_bitrate.set(st.config.bitrate);
                            tx_loaded.set(true);
                        }
                        let client = match &st.client {
                            Some(c) => format!("接收端 {c} 已连接"),
                            None => "等待接收端连接".to_string(),
                        };
                        tx_status.set(format!(
                            "daemon 运行中 · {} · {} · 已发送 {} 帧 / {} 字节",
                            st.listen_addr, client, st.frames_sent, st.bytes_sent
                        ));
                        tx_error.set(st.last_error.unwrap_or_default());
                    }
                }
                Ok(resp) => {
                    tx_running.set(false);
                    tx_error.set(resp.error.unwrap_or_else(|| "daemon 返回错误".to_string()));
                }
                Err(e) => {
                    tx_running.set(false);
                    tx_loaded.set(false);
                    tx_status.set(format!(
                        "krdp-audio-relayd 未运行或无法连接控制 socket：{e}"
                    ));
                    tx_error.set(String::new());
                }
            }
        });
    }

    // ------------------------------------------------------------------
    // Tray icon + menu
    // ------------------------------------------------------------------
    set_tray(
        tray()
            .icon(TRAY_ICON)
            .tooltip("KRdp Audio Relay")
            .on_click(move |_| {
                shown.set(true);
                main_window().focus();
            })
            .menu([
                MenuItem::new("显示主窗口").on_select(move || {
                    shown.set(true);
                    main_window().focus();
                }),
                MenuItem::separator(),
                MenuItem::new("退出").on_select(quit),
            ]),
    );

    // Close button hides the window instead of quitting.
    let mut attrs = WindowAttributes::default();
    attrs.close_on_press = Some(false);

    // ------------------------------------------------------------------
    // Window content (rebuilt whenever the window reopens; signals persist)
    // ------------------------------------------------------------------
    let content = move || {
        let rx_connect_handle = rx_handle.clone();
        let rx_disconnect_handle = rx_handle.clone();

        let receiver_card = view()
            .w_full()
            .gap_3()
            .px_4()
            .py_4()
            .rounded(px(12.0))
            .bg(rgb(0x1f1f26))
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text("接收端 · 在本机播放远端声音")
                            .text_sm()
                            .text_color(rgb(0xffffff)),
                    )
                    .child(
                        text(move || rx_status.get())
                            .text_xs()
                            .text_color(move || {
                                if rx_connected.get() {
                                    rgb(0x34d399)
                                } else {
                                    rgb(0xfbbf24)
                                }
                            }),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .gap_3()
                    .child(
                        view()
                            .flex_1()
                            .child(field("发送端地址", rx_host, "例如 192.168.1.100")),
                    )
                    .child(view().flex_1().child(field("端口", rx_port, "47800"))),
            )
            .child(field(
                "输出设备（留空 = 系统默认）",
                rx_output,
                "默认输出；Linux 可填 sink 名，如 krdp_audio_relay_out",
            ))
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .gap_3()
                    .items_center()
                    .child(btn("连接", true, move || {
                        if rx_running.get() {
                            return;
                        }
                        let host = rx_host.get().trim().to_string();
                        if host.is_empty() {
                            rx_error.set("请填写发送端地址".into());
                            return;
                        }
                        let port: u16 = match rx_port.get().trim().parse::<u16>() {
                            Ok(p) if p > 0 => p,
                            _ => {
                                rx_error.set("端口无效（1-65535）".into());
                                return;
                            }
                        };
                        let out_text = rx_output.get().trim().to_string();
                        let output = if out_text.is_empty() {
                            None
                        } else {
                            Some(out_text)
                        };
                        let cfg = ReceiverConfig {
                            host,
                            port,
                            output,
                            buffer_ms: rx_buffer_ms,
                            record_wav: None,
                        };
                        if let Err(e) = cfg.validate() {
                            rx_error.set(e);
                            return;
                        }
                        let _ = save_json(&receiver_config_path(), &cfg);
                        let handle = ReceiverHandle::start(cfg);
                        *rx_connect_handle.borrow_mut() = Some(handle);
                        rx_running.set(true);
                        rx_connected.set(false);
                        rx_error.set(String::new());
                        rx_status.set("正在连接…".to_string());
                        rx_stats.set(String::new());
                    }))
                    .child(btn("断开", false, move || {
                        if let Some(mut h) = rx_disconnect_handle.borrow_mut().take() {
                            h.stop();
                        }
                        rx_running.set(false);
                        rx_connected.set(false);
                        rx_status.set("已断开".to_string());
                    })),
            )
            .child(
                text(move || rx_stats.get())
                    .text_xs()
                    .text_color(rgb(0x9a9aa5)),
            )
            .child(
                text(move || rx_error.get())
                    .text_xs()
                    .text_color(rgb(0xf87171)),
            );

        #[cfg(target_os = "linux")]
        let sender_card = {
            let codec_toggle_sig = tx_codec;
            view()
                .w_full()
                .gap_3()
                .px_4()
                .py_4()
                .rounded(px(12.0))
                .bg(rgb(0x1f1f26))
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .child(
                            text("发送端 · Linux daemon（krdp-audio-relayd）")
                                .text_sm()
                                .text_color(rgb(0xffffff)),
                        )
                        .child(
                            text(move || {
                                if tx_running.get() {
                                    "daemon 运行中"
                                } else {
                                    "daemon 未运行"
                                }
                            })
                            .text_xs()
                            .text_color(move || {
                                if tx_running.get() {
                                    rgb(0x34d399)
                                } else {
                                    rgb(0x6b7280)
                                }
                            }),
                        ),
                )
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .gap_3()
                        .child(
                            view()
                                .flex_1()
                                .child(field("采集源（monitor）", tx_source, "krdp_audio_relay.monitor")),
                        )
                        .child(view().flex_1().child(field("监听端口", tx_port, "47800"))),
                )
                .child(
                    view()
                        .w_full()
                        .flex_row()
                        .gap_3()
                        .items_center()
                        .child(btn("保存并应用", true, move || {
                            let source = tx_source.get().trim().to_string();
                            let port: u16 = match tx_port.get().trim().parse::<u16>() {
                                Ok(p) if p > 0 => p,
                                _ => {
                                    tx_error.set("端口无效（1-65535）".into());
                                    return;
                                }
                            };
                            let codec = if tx_codec.get() == "pcm" {
                                Codec::Pcm
                            } else {
                                Codec::Opus
                            };
                            let cfg = SenderConfig {
                                source,
                                bind: tx_bind.get(),
                                port,
                                codec,
                                bitrate: tx_bitrate.get(),
                            };
                            match krdp_audio_relay_core::ipc::request(
                                None,
                                &krdp_audio_relay_core::ipc::IpcRequest::SetConfig { config: cfg },
                            ) {
                                Ok(resp) if resp.ok => tx_error.set(String::new()),
                                Ok(resp) => tx_error
                                    .set(resp.error.unwrap_or_else(|| "保存失败".to_string())),
                                Err(e) => tx_error.set(format!("无法连接 daemon：{e}")),
                            }
                        }))
                        .child(btn("切换编码", false, move || {
                            let next = if codec_toggle_sig.get() == "pcm" {
                                "opus"
                            } else {
                                "pcm"
                            };
                            codec_toggle_sig.set(next.to_string());
                        }))
                        .child(
                            text(move || format!("编码: {}", tx_codec.get()))
                                .text_xs()
                                .text_color(rgb(0x9a9aa5)),
                        ),
                )
                .child(
                    text(move || tx_status.get())
                        .text_xs()
                        .text_color(rgb(0x9a9aa5)),
                )
                .child(
                    text(move || tx_error.get())
                        .text_xs()
                        .text_color(rgb(0xf87171)),
                )
        };

        #[cfg(not(target_os = "linux"))]
        let sender_card = view()
            .w_full()
            .gap_1()
            .px_4()
            .py_4()
            .rounded(px(12.0))
            .bg(rgb(0x1f1f26))
            .child(
                text("发送端 · 仅 Linux")
                    .text_sm()
                    .text_color(rgb(0xffffff)),
            )
            .child(
                text("发送端 daemon（krdp-audio-relayd）需要 PipeWire/PulseAudio，仅支持 Linux；本端作为接收端使用。")
                    .text_xs()
                    .text_color(rgb(0x9a9aa5)),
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
                            .gap_1()
                            .child(text("KRdp Audio Relay").text_xl().text_color(rgb(0xffffff)))
                            .child(
                                text("局域网低延迟远程音频 · Opus 10 ms / 48 kHz · 仅用于可信 LAN / VPN（未加密）")
                                    .text_xs()
                                    .text_color(rgb(0x8a8a98)),
                            ),
                    )
                    .child(receiver_card)
                    .child(sender_card)
                    .child(
                        text("提示：在系统混音器里把要转发的声音路由到虚拟输出设备「KRdp Audio Relay (Remote)」。关闭窗口会隐藏到托盘；退出请使用托盘菜单。")
                            .text_xs()
                            .text_color(rgb(0x7a7a88)),
                    ),
            )
    };

    app_window()
        .id("main")
        .title("KRdp Audio Relay".to_string())
        .attributes(attrs)
        .open(shown)
        .on_close_press(move |_| shown.set(false))
        .content(content)
}
