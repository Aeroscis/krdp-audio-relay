//! KRdp Audio Relay Receiver — NSH (Native Shell) tray/window GUI.
//!
//! This is a receiver-only process: it connects to a sender daemon, plays the
//! received audio on the system's default output device and stays in the system
//! tray. Sender configuration is a separate process (`krdp-audio-relay-send-gui`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use nsh_base::{select, tooltip, SelectEntry, SelectItem};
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
use krdp_audio_relay_core::i18n::{normalize_ui_language, ui_language_name, UI_LANGUAGES};

#[cfg(target_os = "linux")]
const RECV_AUTOSTART_ID: &str = "krdp-audio-relay-recv-gui.desktop";
#[cfg(target_os = "windows")]
const RECV_AUTOSTART_ID: &str = "KrdpAudioRelayReceiver";
#[cfg(not(any(target_os = "linux", target_os = "windows")))]
const RECV_AUTOSTART_ID: &str = "krdp-audio-relay-recv-gui.desktop";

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
    krdp_audio_relay_core::i18n::ui_text(lang, zh, en)
}

fn help_tip(lang: Signal<String>, zh: &'static str, en: &'static str) -> impl IntoElement {
    view()
        .w(px(26.0))
        .h(px(26.0))
        .flex_shrink_0()
        .flex_row()
        .rounded_full()
        .bg(rgb(0x34343f))
        .items_center()
        .justify_center()
        .child(
            text("?")
                .text_sm().pt(px(1.0))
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
                        .text_sm().pt(px(1.0))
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
                        .text_sm().pt(px(1.0))
                        .whitespace_nowrap()
                        .flex_shrink_0()
                        .text_color(rgb(0xb4b4c2)),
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
        .text_sm().pt(px(1.0))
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
                .text_sm().pt(px(1.0))
                .text_color(rgb(0xffffff))
                .whitespace_nowrap(),
        )
}

fn language_select(lang: Signal<String>, lang_flip: Signal<bool>) -> impl IntoElement {
    select()
        .items(
            UI_LANGUAGES
                .iter()
                .map(|&(code, name)| SelectItem::new(code, name))
                .collect::<Vec<_>>(),
        )
        .value(move || Some(lang.get().into()))
        .on_change(move |next: &Option<SharedString>| {
            if let Some(v) = next {
                let next_code = v.to_string();
                if let Some(code) = normalize_ui_language(&next_code) {
                    if lang.get() != code {
                        lang.set(code.to_string());
                        lang_flip.set(!lang_flip.get());
                    }
                    let _ = save_json(
                        &ui_config_path(),
                        &UiConfig {
                            language: code.to_string(),
                            language_explicit: true,
                        },
                    );
                }
            }
        })
        .accessibility_label("Language")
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
                .child(text(item.title.clone()).text_sm().pt(px(1.0)).text_color(rgb(0xe6e6ea)))
        })
        .trigger(
            view()
                .flex_shrink_0()
                .w(px(112.0))
                .h(px(30.0))
                .flex_row()
                .items_center()
                .justify_between()
                .px_3()
                .rounded(px(4.0))
                .bg(rgb(0x2a2a33))
                .child(
                    text(move || ui_language_name(lang.get().as_str()))
                        .text_sm().pt(px(1.0))
                        .text_color(rgb(0xffffff))
                        .whitespace_nowrap(),
                )
                .child(text("▾").text_sm().pt(px(1.0)).text_color(rgb(0x9a9aa5))),
        )
}

fn settings_button(
    lang: Signal<String>,
    settings_open: Signal<bool>,
    on_open: impl Fn() + 'static,
) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .justify_center()
        .w(px(34.0))
        .h(px(30.0))
        .rounded(px(4.0))
        .bg(rgb(0x2a2a33))
        .active(|s| s.opacity(0.7))
        .on_press(move || {
            on_open();
            settings_open.set(true);
        })
        .tooltip(
            tooltip()
                .placement(Placement::Bottom)
                .rounded_md()
                .bg(rgb(0x2b2b36))
                .px_2()
                .py_1()
                .child(
                    text(move || tr(lang.get().as_str(), "设置", "Settings"))
                        .text_sm().pt(px(1.0))
                        .text_color(rgb(0xe6e6ea)),
                ),
        )
        .child(
            text("⚙")
                .text_lg().pt(px(1.0))
                .text_color(rgb(0xffffff))
                .whitespace_nowrap(),
        )
}

fn toggle_switch(
    lang: Signal<String>,
    on: Signal<bool>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    view()
        .flex_shrink_0()
        .justify_center()
        .min_w(px(88.0))
        .min_h(px(34.0))
        .px_3()
        .py_1()
        .rounded(px(6.0))
        .bg(move || {
            if on.get() {
                rgb(0x2563eb)
            } else {
                rgb(0x34343f)
            }
        })
        .active(|s| s.opacity(0.7))
        .on_press(move || on_change(!on.get()))
        .child(
            text(move || {
                if on.get() {
                    tr(lang.get().as_str(), "已开启", "On")
                } else {
                    tr(lang.get().as_str(), "已关闭", "Off")
                }
            })
            .text_sm().pt(px(1.0))
            .text_color(rgb(0xffffff))
            .whitespace_nowrap(),
        )
}

fn settings_row(
    lang: Signal<String>,
    zh: &'static str,
    en: &'static str,
    help_zh: &'static str,
    help_en: &'static str,
    control: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .min_h(px(42.0))
        .flex_shrink_0()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .child(
            view()
                .flex_1()
                .min_w(px(0.0))
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    text(move || tr(lang.get().as_str(), zh, en))
                        .text_sm().pt(px(1.0))
                        .whitespace_normal()
                        .text_color(rgb(0xe6e6ea)),
                )
                .child(help_tip(lang, help_zh, help_en)),
        )
        .child(control)
}

fn about_row(
    lang: Signal<String>,
    zh: &'static str,
    en: &'static str,
    value: impl IntoElement,
) -> impl IntoElement {
    view()
        .w_full()
        .flex_shrink_0()
        .flex_row()
        .items_start()
        .gap_3()
        .child(
            view().w(px(112.0)).flex_shrink_0().child(
                text(move || tr(lang.get().as_str(), zh, en))
                    .text_sm().pt(px(1.0))
                    .text_color(rgb(0x9a9aa5))
                    .whitespace_nowrap(),
            ),
        )
        .child(view().flex_1().min_w(px(0.0)).child(value))
}

fn settings_page(
    lang: Signal<String>,
    lang_flip: Signal<bool>,
    settings_open: Signal<bool>,
    recv_autostart: Signal<bool>,
    settings_error: Signal<String>,
    role_zh: &'static str,
    role_en: &'static str,
) -> impl IntoElement {
    const PROJECT_URL: &str = "https://github.com/Aeroscis/krdp-audio-relay";
    let close = move || settings_open.set(false);
    let version = env!("CARGO_PKG_VERSION");
    view()
        .flex_1()
        .w_full()
        .bg(rgb(0x141418))
        .text_color(rgb(0xe6e6ea))
        .child(
            view()
                .flex_1()
                .w_full()
                .gap_3()
                .px_6()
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
                                .gap_1()
                                .child(
                                    text(move || tr(lang.get().as_str(), "设置", "Settings"))
                                        .text_xl().pt(px(1.0))
                                        .text_color(rgb(0xffffff)),
                                )
                                .child(text("KRdp Audio Relay").text_sm().pt(px(1.0)).text_color(rgb(0x9a9aa5))),
                        )
                        .child(btn(lang, "返回", "Back", false, close)),
                )
                .child(
                    view()
                        .w_full()
                        .flex_shrink_0()
                        .gap_3()
                        .px_5()
                        .py_4()
                        .rounded(px(12.0))
                        .bg(rgb(0x1f1f26))
                        .child(settings_row(
                            lang,
                            "界面语言",
                            "Language",
                            "选择界面显示语言；更改后立即生效并保存。",
                            "Choose the display language for the interface.",
                            language_select(lang, lang_flip),
                        ))
                        .child(settings_row(
                            lang,
                            "开机自启（接收端）",
                            "Launch receiver at login",
                            "登录系统时自动启动接收端 GUI。",
                            "Launch the receiver GUI automatically when you sign in.",
                            toggle_switch(lang, recv_autostart, move |next| {
                                match krdp_audio_relay_core::autostart::set_enabled(
                                    RECV_AUTOSTART_ID,
                                    "KRdp Audio Relay Receiver",
                                    next,
                                ) {
                                    Ok(()) => {
                                        recv_autostart.set(next);
                                        settings_error.set(String::new());
                                    }
                                    Err(e) => settings_error.set(format!(
                                        "{}: {e}",
                                        tr(
                                            lang.get().as_str(),
                                            "更新开机自启失败",
                                            "Failed to update autostart"
                                        )
                                    )),
                                }
                            }),
                        ))
                        .child(
                            text(move || settings_error.get())
                                .text_sm().pt(px(1.0))
                                .whitespace_normal()
                                .text_color(rgb(0xf87171)),
                        ),
                )
                .child(
                    view()
                        .w_full()
                        .flex_shrink_0()
                        .gap_3()
                        .px_5()
                        .py_4()
                        .rounded(px(12.0))
                        .bg(rgb(0x1f1f26))
                        .child(
                            text(move || tr(lang.get().as_str(), "关于", "About"))
                                .text_lg().pt(px(1.0))
                                .text_color(rgb(0xffffff)),
                        )
                        .child(about_row(
                            lang,
                            "软件版本",
                            "Software version",
                            text(move || {
                                format!(
                                    "v{} · {}",
                                    version,
                                    tr(lang.get().as_str(), role_zh, role_en)
                                )
                            })
                            .text_sm().pt(px(1.0))
                            .text_color(rgb(0xe6e6ea))
                            .whitespace_nowrap(),
                        ))
                        .child(about_row(
                            lang,
                            "项目地址",
                            "Project URL",
                            text(PROJECT_URL)
                                .text_sm().pt(px(1.0))
                                .text_color(rgb(0x7aa2ff))
                                .whitespace_nowrap(),
                        ))
                        .child(about_row(
                            lang,
                            "界面框架",
                            "UI framework",
                            text("Rust · NSH 0.9.0")
                                .text_sm().pt(px(1.0))
                                .text_color(rgb(0xe6e6ea))
                                .whitespace_nowrap(),
                        ))
                        .child(about_row(
                            lang,
                            "传输协议",
                            "Transport",
                            text("TCP v1 · Opus 10 ms / PCM s16le")
                                .text_sm().pt(px(1.0))
                                .text_color(rgb(0xe6e6ea))
                                .whitespace_nowrap(),
                        ))
                        .child(about_row(
                            lang,
                            "许可证",
                            "License",
                            text("MIT OR Apache-2.0")
                                .text_sm().pt(px(1.0))
                                .text_color(rgb(0xe6e6ea))
                                .whitespace_nowrap(),
                        ))
                        .child(about_row(
                            lang,
                            "功能说明",
                            "Description",
                            text(move || {
                                tr(
                                    lang.get().as_str(),
                                    "KRdp 暂不支持 RDP 音频重定向。本工具在 Linux 发送端采集虚拟 sink 的声音，经局域网 TCP 实时转发到接收端播放。",
                                    "KRdp does not support RDP audio redirection yet. This tool captures a virtual sink on the Linux sender and relays it over LAN TCP for the receiver to play.",
                                )
                            })
                            .text_sm().pt(px(1.0))
                            .text_color(rgb(0xc8c8d0))
                            .whitespace_normal(),
                        )),
                )
                .child(view().w_full().flex_1())
                .child(
                    view()
                        .w_full()
                        .flex_shrink_0()
                        .flex_row()
                        .justify_end()
                        .child(btn(lang, "关闭", "Close", true, close)),
                ),
        )
}

#[component]
pub fn App() -> impl IntoElement {
    // Stay alive in the tray when the window is closed.
    set_quit_mode(QuitMode::Explicit);
    let shown = signal(true);
    let settings_open = signal(false);
    let settings_error = signal(String::new());
    let recv_autostart = signal(krdp_audio_relay_core::autostart::is_enabled(
        RECV_AUTOSTART_ID,
    ));

    let ui_cfg = load_json_or_default::<UiConfig>(&ui_config_path());
    let lang = signal(ui_cfg.startup_language().to_string());
    let lang_flip = signal(false);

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
    // The layout is designed for 640×500; prevent shrinking below that while
    // still allowing the window to be enlarged freely.
    attrs.min_size = Some(Some(size(px(640.0), px(600.0))));

    // Window content (rebuilt whenever the window reopens; signals persist).
    let build_ui = move || {
        let rx_connect_handle = rx_handle.clone();
        let rx_disconnect_handle = rx_handle.clone();

        let receiver_card = view()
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
                    .min_h(px(26.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        text(move || tr(lang.get().as_str(), "接收端", "Receiver"))
                            .text_sm().pt(px(1.0))
                            .whitespace_nowrap()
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
                        .text_sm().pt(px(1.0))
                        .whitespace_nowrap()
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
                    .min_h(px(72.0))
                    .flex_shrink_0()
                    .flex_row()
                    .gap_3()
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(72.0))
                            .flex_shrink_0()
                            .child(labeled(
                                lang,
                                "发送端地址",
                                "Sender address",
                                "运行 krdp-audio-relayd 的机器地址。Windows 端填 Linux 机器的局域网 IP（如 192.168.1.100）。",
                                "Address of the machine running krdp-audio-relayd. On Windows, enter the Linux machine's LAN IP (e.g. 192.168.1.100).",
                                text_input(rx_host, "192.168.1.100"),
                            )),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(72.0))
                            .flex_shrink_0()
                            .child(labeled(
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
                    .min_h(px(38.0))
                    .flex_shrink_0()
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
                    .min_h(px(28.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_1()
                    .child(
                        text(move || tr(lang.get().as_str(), "延迟", "Latency"))
                            .text_sm().pt(px(1.0))
                            .whitespace_nowrap()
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
                        .text_lg().pt(px(1.0))
                        .whitespace_nowrap()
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
                    .text_sm().pt(px(1.0))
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
                                                tr(lang.get().as_str(), "接收端", "Receiver")
                                            )
                                        })
                                        .text_xl().pt(px(1.0))
                                        .whitespace_nowrap()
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
                                        .text_sm().pt(px(1.0))
                                        .whitespace_nowrap()
                                        .flex_shrink_0()
                                        .text_color(rgb(0x8a8a98)),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_shrink_0()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .child(settings_button(lang, settings_open, move || {
                                        recv_autostart.set(
                                            krdp_audio_relay_core::autostart::is_enabled(
                                                RECV_AUTOSTART_ID,
                                            ),
                                        );
                                        settings_error.set(String::new());
                                    })),
                            ),
                    )
                    .child(receiver_card)
                    .child(
                        text(move || {
                            tr(
                                lang.get().as_str(),
                                "提示：播放到系统默认输出；关闭隐藏到托盘，退出请用托盘菜单。",
                                "Tip: plays on the default output. Close hides to tray; quit from the tray menu.",
                            )
                        })
                        .text_sm().pt(px(1.0))
                        .flex_shrink_0()
                        .text_color(rgb(0x9a9aa5)),
                    ),
            )
    };

    // Rebuild the whole UI tree when the language changes so NSH 0.9 measures
    // every label/button from scratch with the new strings (in-place reactive
    // text changes on Linux can keep stale flex-height/width metrics and clip
    // text).
    let build_settings = move || {
        settings_page(
            lang,
            lang_flip,
            settings_open,
            recv_autostart,
            settings_error,
            "接收端 GUI",
            "Receiver GUI",
        )
    };
    let content = move || {
        let build_for_lang = build_ui.clone();
        let build_for_settings = build_settings.clone();
        when(
            move || settings_open.get(),
            move || {
                let first = build_for_settings.clone();
                let second = build_for_settings.clone();
                when(move || lang_flip.get(), move || first()).otherwise(move || second())
            },
        )
        .otherwise(move || {
            let first = build_for_lang.clone();
            let second = build_for_lang.clone();
            when(move || lang_flip.get(), move || first()).otherwise(move || second())
        })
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
