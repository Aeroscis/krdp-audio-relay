//! KRdp Audio Relay Receiver — NSH (Native Shell) tray/window GUI.
//!
//! This is a receiver-only process: it connects to a sender daemon, plays the
//! received audio on the system's default output device and stays in the system
//! tray. Sender configuration is a separate process (`krdp-audio-relay-send-gui`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use nsh_base::tooltip;
use nsh_core::desktop::{QuitMode, WindowAttributes};
use nsh_core::element::desktop::{
    main_window, quit, set_quit_mode, set_tray, tray, window as app_window, MenuItem,
};
use nsh_core::element::input;
use nsh_core::prelude::*;

use krdp_audio_relay_core::config::{
    load_json_or_default, receiver_config_path, save_json, ui_config_path, ReceiverConfig,
    UiConfig, MAX_BUFFER_MS, MIN_BUFFER_MS,
};
use krdp_audio_relay_core::{ReceiverHandle, ReceiverStatus};

// Embedded as a data URI: NSH's Linux tray loader does not resolve `asset:`
// paths, while `data:` sources work on every desktop backend.
const TRAY_ICON: &str = "data:image/png;base64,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";

/// UI set registered with NSH and exposed to TSX as
/// `org.aeroscis.krdpaudio.receiver/native`.
#[native_module("org.aeroscis.krdpaudio.receiver/native")]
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
        .w(px(18.0))
        .h(px(18.0))
        .flex_shrink_0()
        .rounded_full()
        .bg(rgb(0x34343f))
        .items_center()
        .justify_center()
        .child(text("?").text_xs().text_color(rgb(0xffffff)))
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
        .child(
            view()
                .w_full()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    text(move || tr(lang.get().as_str(), zh, en))
                        .text_xs()
                        .text_color(rgb(0x9a9aa5)),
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
        .px_4()
        .py_2()
        .rounded(px(6.0))
        .bg(if primary { rgb(0x2563eb) } else { rgb(0x34343f) })
        .active(|s| s.opacity(0.7))
        .on_press(on_press)
        .child(
            text(move || tr(lang.get().as_str(), zh, en))
                .text_sm()
                .text_color(rgb(0xffffff)),
        )
}

fn lang_button(label: &'static str, code: &'static str, lang: Signal<String>) -> impl IntoElement {
    view()
        .px_2()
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
        .child(text(label).text_xs().text_color(rgb(0xffffff)))
}

fn lang_switch(lang: Signal<String>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .gap_2()
        .child(lang_button("中文", "zh", lang))
        .child(lang_button("English", "en", lang))
}

#[component]
pub fn App() -> impl IntoElement {
    // Stay alive in the tray when the window is closed.
    set_quit_mode(QuitMode::Explicit);
    let shown = signal(true);

    let ui_cfg = load_json_or_default::<UiConfig>(&ui_config_path());
    let lang = signal(ui_cfg.language().to_string());

    let initial_rx = load_json_or_default::<ReceiverConfig>(&receiver_config_path());
    let rx_host = signal(initial_rx.host.clone());
    let rx_port = signal(initial_rx.port.to_string());
    let rx_buffer = signal(initial_rx.buffer_ms.to_string());
    let rx_running = signal(false);
    let rx_connected = signal(false);
    let rx_codec = signal(String::new());
    let rx_latency = signal(None::<u32>);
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
            rx_codec.set(s.codec.clone());
            rx_latency.set(if s.connected {
                Some(s.queued_ms + s.device_latency_ms.max(0.0).round() as u32)
            } else {
                None
            });
            rx_error.set(s.last_error.unwrap_or_default());
        });
    }

    // Tray icon + localized menu; re-registered when the language changes.
    effect(move || {
        let l = lang.get();
        set_tray(
            tray()
                .icon(TRAY_ICON)
                .tooltip("KRdp Audio Relay Receiver")
                .on_click(move |_| {
                    shown.set(true);
                    main_window().focus();
                })
                .menu([
                    MenuItem::new(tr(l.as_str(), "显示主窗口", "Show main window")).on_select(move || {
                        shown.set(true);
                        main_window().focus();
                    }),
                    MenuItem::separator(),
                    MenuItem::new(tr(l.as_str(), "退出", "Quit")).on_select(quit),
                ]),
        );
    });

    // Close button hides the window instead of quitting.
    let mut attrs = WindowAttributes::default();
    attrs.close_on_press = Some(false);

    // Window content (rebuilt whenever the window reopens; signals persist).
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
                        text(move || tr(lang.get().as_str(), "接收端", "Receiver"))
                            .text_sm()
                            .text_color(rgb(0xffffff)),
                    )
                    .child(
                        text(move || {
                            if rx_connected.get() {
                                let codec = rx_codec.get();
                                if codec.is_empty() {
                                    tr(lang.get().as_str(), "已连接", "Connected").to_string()
                                } else {
                                    format!(
                                        "{} · {}",
                                        tr(lang.get().as_str(), "已连接", "Connected"),
                                        codec
                                    )
                                }
                            } else if rx_running.get() {
                                tr(lang.get().as_str(), "未连接（重试中…）", "Disconnected (retrying…)")
                                    .to_string()
                            } else {
                                tr(lang.get().as_str(), "未连接", "Disconnected").to_string()
                            }
                        })
                        .text_xs()
                        .text_color(move || {
                            if rx_connected.get() {
                                rgb(0x34d399)
                            } else if rx_running.get() {
                                rgb(0xfbbf24)
                            } else {
                                rgb(0x8a8a98)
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
                        view().flex_1().child(labeled(
                            lang,
                            "发送端地址",
                            "Sender address",
                            "运行 krdp-audio-relayd 的机器地址。Windows 端填 Linux 机器的局域网 IP（如 192.168.1.100）。",
                            "Address of the machine running krdp-audio-relayd. On Windows, enter the Linux machine's LAN IP (e.g. 192.168.1.100).",
                            text_input(rx_host, "192.168.1.100"),
                        )),
                    )
                    .child(
                        view().flex_1().child(labeled(
                            lang,
                            "端口",
                            "Port",
                            "发送端的 TCP 监听端口，默认 47800。",
                            "The sender's TCP listening port, default 47800.",
                            text_input(rx_port, "47800"),
                        )),
                    ),
            )
            .child(labeled(
                lang,
                "预缓冲（毫秒）",
                "Pre-buffer (ms)",
                "播放前预填充的缓冲（10–500 ms，默认 40）。越大越能吸收网络抖动但延迟更高；越小延迟越低但更容易欠载。",
                "Pre-buffer before playback starts (10–500 ms, default 40). Larger absorbs more network jitter but adds latency; smaller lowers latency but risks underruns.",
                text_input(rx_buffer, "40"),
            ))
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .gap_3()
                    .items_center()
                    .child(btn(lang, "连接", "Connect", true, move || {
                        if rx_running.get() {
                            return;
                        }
                        let host = rx_host.get().trim().to_string();
                        if host.is_empty() {
                            rx_error.set(
                                tr(lang.get().as_str(), "请填写发送端地址", "Please enter the sender address")
                                    .to_string(),
                            );
                            return;
                        }
                        let port: u16 = match rx_port.get().trim().parse::<u16>() {
                            Ok(p) if p > 0 => p,
                            _ => {
                                rx_error.set(
                                    tr(lang.get().as_str(), "端口无效（1-65535）", "Invalid port (1-65535)")
                                        .to_string(),
                                );
                                return;
                            }
                        };
                        let buffer_ms: u32 = match rx_buffer.get().trim().parse::<u32>() {
                            Ok(v) if (MIN_BUFFER_MS..=MAX_BUFFER_MS).contains(&v) => v,
                            _ => {
                                rx_error.set(
                                    tr(
                                        lang.get().as_str(),
                                        "预缓冲无效（10-500 ms）",
                                        "Invalid pre-buffer (10-500 ms)",
                                    )
                                    .to_string(),
                                );
                                return;
                            }
                        };
                        let cfg = ReceiverConfig {
                            host,
                            port,
                            output: None,
                            buffer_ms,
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
                        rx_latency.set(None);
                        rx_error.set(String::new());
                    }))
                    .child(btn(lang, "断开", "Disconnect", false, move || {
                        if let Some(mut h) = rx_disconnect_handle.borrow_mut().take() {
                            h.stop();
                        }
                        rx_running.set(false);
                        rx_connected.set(false);
                        rx_latency.set(None);
                    })),
            )
            .child(
                view()
                    .w_full()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        text(move || tr(lang.get().as_str(), "延迟", "Latency"))
                            .text_sm()
                            .text_color(rgb(0xe6e6ea)),
                    )
                    .child(help_tip(
                        lang,
                        "从接收到播放的估计延迟：播放缓冲 + 输出设备延迟。",
                        "Estimated latency from receive to playback: playout buffer + output device latency.",
                    ))
                    .child(
                        text(move || match rx_latency.get() {
                            Some(ms) => format!("  {ms} ms"),
                            None => "  —".to_string(),
                        })
                        .text_lg()
                        .text_color(move || {
                            if rx_latency.get().is_some() {
                                rgb(0x34d399)
                            } else {
                                rgb(0x8a8a98)
                            }
                        }),
                    ),
            )
            .child(
                text(move || rx_error.get())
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
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .child(
                                view()
                                    .flex_1()
                                    .gap_1()
                                    .child(
                                        text(move || {
                                            format!(
                                                "KRdp Audio Relay · {}",
                                                tr(lang.get().as_str(), "接收端", "Receiver")
                                            )
                                        })
                                        .text_xl()
                                        .text_color(rgb(0xffffff)),
                                    )
                                    .child(
                                        text(move || {
                                            tr(
                                                lang.get().as_str(),
                                                "接收端 · 在本机播放远端声音",
                                                "Receiver · plays remote audio locally",
                                            )
                                        })
                                        .text_xs()
                                        .text_color(rgb(0x8a8a98)),
                                    ),
                            )
                            .child(lang_switch(lang)),
                    )
                    .child(receiver_card)
                    .child(
                        text(move || {
                            tr(
                                lang.get().as_str(),
                                "提示：声音播放到系统默认输出设备。关闭窗口会隐藏到托盘；退出请使用托盘菜单。",
                                "Tip: audio plays to the system default output device. Closing the window hides it to the tray; use the tray menu to quit.",
                            )
                        })
                        .text_xs()
                        .text_color(rgb(0x7a7a88)),
                    ),
            )
    };

    app_window()
        .id("main")
        .title(move || {
            format!(
                "KRdp Audio Relay · {}",
                tr(lang.get().as_str(), "接收端", "Receiver")
            )
        })
        .attributes(attrs)
        .open(shown)
        .on_close_press(move |_| shown.set(false))
        .content(content)
}
