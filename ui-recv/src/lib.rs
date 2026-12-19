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
const TRAY_ICON: &str = "data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHZpZXdCb3g9IjAgMCAyNTYgMjU2IiB3aWR0aD0iMjU2IiBoZWlnaHQ9IjI1NiI+CiAgPGRlZnM+CiAgICA8bGluZWFyR3JhZGllbnQgaWQ9ImJnIiB4MT0iMCIgeTE9IjAiIHgyPSIxIiB5Mj0iMSI+CiAgICAgIDxzdG9wIG9mZnNldD0iMCIgc3RvcC1jb2xvcj0iIzJkZDRiZiIvPgogICAgICA8c3RvcCBvZmZzZXQ9IjEiIHN0b3AtY29sb3I9IiMwZDk0ODgiLz4KICAgIDwvbGluZWFyR3JhZGllbnQ+CiAgPC9kZWZzPgogIDxyZWN0IHg9IjgiIHk9IjgiIHdpZHRoPSIyNDAiIGhlaWdodD0iMjQwIiByeD0iNTYiIGZpbGw9InVybCgjYmcpIi8+CiAgPHBhdGggZD0iTTY4IDE0NHYtMThjMC00MCAyNi03MiA2MC03MnM2MCAzMiA2MCA3MnYxOCIgZmlsbD0ibm9uZSIgc3Ryb2tlPSIjZmZmZmZmIiBzdHJva2Utd2lkdGg9IjE2IiBzdHJva2UtbGluZWNhcD0icm91bmQiLz4KICA8cmVjdCB4PSI1NCIgeT0iMTI4IiB3aWR0aD0iMzgiIGhlaWdodD0iNjgiIHJ4PSIxNiIgZmlsbD0iI2ZmZmZmZiIvPgogIDxyZWN0IHg9IjE2NCIgeT0iMTI4IiB3aWR0aD0iMzgiIGhlaWdodD0iNjgiIHJ4PSIxNiIgZmlsbD0iI2ZmZmZmZiIvPgogIDxwYXRoIGQ9Ik0xMjggMTEydjQ0bS0xMi0xMiAxMiAxMiAxMi0xMiIgZmlsbD0ibm9uZSIgc3Ryb2tlPSIjMGY3NjZlIiBzdHJva2Utd2lkdGg9IjkiIHN0cm9rZS1saW5lY2FwPSJyb3VuZCIgc3Ryb2tlLWxpbmVqb2luPSJyb3VuZCIvPgo8L3N2Zz4K";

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
                                        text("KRdp Audio Relay")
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
            if lang.get() == "en" {
                "KRdp Audio Relay - Receiver".to_string()
            } else {
                "KRdp Audio Relay - 接收端".to_string()
            }
        })
        .attributes(attrs)
        .open(shown)
        .on_close_press(move |_| shown.set(false))
        .content(content)
}
