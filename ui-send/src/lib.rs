//! KRdp Audio Relay Sender — NSH (Native Shell) sender configuration GUI (Linux only).
//!
//! This is a separate process from the headless `krdp-audio-relayd` daemon and
//! from the receiver GUI (`krdp-audio-relay-recv-gui`). It only talks to the
//! daemon over the local Unix-socket JSON IPC.

use std::time::Duration;

use nsh_core::element::desktop::window as app_window;
use nsh_core::element::input;
use nsh_core::prelude::*;

use krdp_audio_relay_core::config::{Codec, SenderConfig};

/// UI set registered with NSH and exposed to TSX as
/// `org.aeroscis.krdpaudio.sender/native`.
#[native_module("org.aeroscis.krdpaudio.sender/native")]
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
    let tx_running = signal(false);
    let tx_loaded = signal(false);
    let tx_source = signal(String::new());
    let tx_port = signal(String::new());
    let tx_bind = signal(String::from("0.0.0.0"));
    let tx_codec = signal(String::from("opus"));
    let tx_bitrate = signal(128_000u32);
    let tx_status = signal(String::new());
    let tx_error = signal(String::new());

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
                        "krdp-audio-relayd 运行中 · {} · {} · 已发送 {} 帧 / {} 字节",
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

    let content = move || {
        let codec_toggle_sig = tx_codec;

        let sender_card = view()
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
                        text("发送端 · krdp-audio-relayd")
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
                            Ok(resp) => {
                                tx_error.set(resp.error.unwrap_or_else(|| "保存失败".to_string()))
                            }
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
                                text("发送端配置 GUI · 通过本地 Unix socket 控制 krdp-audio-relayd")
                                    .text_xs()
                                    .text_color(rgb(0x8a8a98)),
                            ),
                    )
                    .child(sender_card)
                    .child(
                        text("提示：在系统混音器里把要转发的声音路由到虚拟输出设备「KRdp Audio Relay (Remote)」。保存后端口立即生效，采集源/编码对新连接生效。")
                            .text_xs()
                            .text_color(rgb(0x7a7a88)),
                    )
                    .child(
                        text("bind 与 bitrate 请在 ~/.config/krdp-audio-relay/sender.json 或 krdp-audio-relayd 命令行参数中修改。")
                            .text_xs()
                            .text_color(rgb(0x7a7a88)),
                    ),
            )
    };

    app_window()
        .id("main")
        .title("KRdp Audio Relay Sender".to_string())
        .content(content)
}
