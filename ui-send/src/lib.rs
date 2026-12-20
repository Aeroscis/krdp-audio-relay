//! KRdp Audio Relay Sender — NSH (Native Shell) sender configuration GUI (Linux only).
//!
//! This is a separate process from the headless `krdp-audio-relayd` daemon and
//! from the receiver GUI (`krdp-audio-relay-recv-gui`). It talks to the daemon
//! over the local Unix-socket JSON IPC and can start/stop the user service.

use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use nsh_base::{select, tooltip, SelectEntry, SelectItem};
use nsh_core::desktop::{QuitMode, WindowAttributes};
use nsh_core::element::desktop::{
    main_window, quit, set_quit_mode, set_tray, tray, window as app_window, MenuItem,
};
use nsh_core::element::input;
use nsh_core::prelude::*;

use krdp_audio_relay_core::config::{
    load_json_or_default, save_json, sender_config_path, ui_config_path, Codec, SenderConfig,
    UiConfig, MAX_BITRATE, MIN_BITRATE,
};
use krdp_audio_relay_core::ipc::{self, IpcRequest};
use krdp_audio_relay_core::i18n::{normalize_ui_language, ui_language_name, UI_LANGUAGES};

const SEND_AUTOSTART_ID: &str = "krdp-audio-relay-send-gui.desktop";

// Embedded as PNG (data URI): NSH 0.9 Linux treats SVG tray icons as a
// monochrome template and paints them solid white/black.
const SENDER_TRAY_ICON: &str = "data:image/png;base64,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";

/// UI set registered with NSH and exposed to TSX as
/// `org.aeroscis.krdpaudio.sender/native`.
#[native_module("org.aeroscis.krdpaudio.sender/native")]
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
    sender_autostart: Signal<bool>,
    daemon_autostart: Signal<bool>,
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
                            "开机自启（发送端配置）",
                            "Launch sender config at login",
                            "登录系统时自动启动发送端配置 GUI。",
                            "Launch the sender configuration GUI automatically when you sign in.",
                            toggle_switch(lang, sender_autostart, move |next| {
                                match krdp_audio_relay_core::autostart::set_enabled(
                                    SEND_AUTOSTART_ID,
                                    "KRdp Audio Relay Sender",
                                    next,
                                ) {
                                    Ok(()) => {
                                        sender_autostart.set(next);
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
                        .child(settings_row(
                            lang,
                            "开机自启（发送端 daemon，systemd）",
                            "Start sender daemon at login (systemd)",
                            "启用 krdp-audio-relayd 的 systemd 用户服务，登录时自动启动发送端 daemon。",
                            "Enable the krdp-audio-relayd systemd user service so the sender daemon starts when you sign in.",
                            toggle_switch(lang, daemon_autostart, move |next| {
                                match set_daemon_autostart(next) {
                                    Ok(()) => {
                                        daemon_autostart.set(daemon_autostart_enabled());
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

fn daemon_autostart_enabled() -> bool {
    Command::new("systemctl")
        .args(["--user", "is-enabled", "krdp-audio-relayd.service"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn set_daemon_autostart(enable: bool) -> Result<(), String> {
    let action = if enable { "enable" } else { "disable" };
    let out = Command::new("systemctl")
        .args(["--user", action, "krdp-audio-relayd.service"])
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
    // Stay alive in the system tray when the window is closed.
    set_quit_mode(QuitMode::Explicit);
    let shown = signal(true);
    let settings_open = signal(false);
    let settings_error = signal(String::new());
    let sender_autostart = signal(krdp_audio_relay_core::autostart::is_enabled(
        SEND_AUTOSTART_ID,
    ));
    let daemon_autostart = signal(daemon_autostart_enabled());

    let ui_cfg = load_json_or_default::<UiConfig>(&ui_config_path());
    let lang = signal(ui_cfg.startup_language().to_string());
    let lang_flip = signal(false);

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

    // Tray icon + localized menu; re-registered when the language changes.
    effect(move || {
        let l = lang.get();
        set_tray(
            tray()
                .icon(SENDER_TRAY_ICON)
                .tooltip("KRdp Audio Relay Sender")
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
                            .text_sm().pt(px(1.0))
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
                            .text_sm().pt(px(1.0))
                            .text_color(rgb(0xe6e6ea)),
                    )
                    .child(text("▾").text_sm().pt(px(1.0)).text_color(rgb(0x9a9aa5))),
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
                                    .text_sm().pt(px(1.0))
                                    .text_color(rgb(0xffffff)),
                            )
                            .child(
                                text(move || daemon_state())
                                    .text_sm().pt(px(1.0))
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
                                .text_sm().pt(px(1.0))
                                .text_color(rgb(0xffffff))
                                .whitespace_nowrap(),
                            ),
                    ),
            )
            .child(source_field)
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
                            .child(bind_field),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(72.0))
                            .flex_shrink_0()
                            .child(port_field),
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
                            .child(codec_field),
                    )
                    .child(
                        view()
                            .flex_1()
                            .min_w(px(0.0))
                            .min_h(px(72.0))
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
                    .min_h(px(24.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || tr(lang.get().as_str(), "监听地址", "Listen address"))
                            .text_sm().pt(px(1.0))
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .text_color(rgb(0xb4b4c2)),
                    )
                    .child(
                        text(move || {
                            if tx_running.get() {
                                tx_listen_addr.get()
                            } else {
                                "—".to_string()
                            }
                        })
                        .text_sm().pt(px(1.0))
                        .whitespace_nowrap()
                        .text_color(rgb(0xe6e6ea)),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .min_h(px(24.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || tr(lang.get().as_str(), "接收端", "Receiver"))
                            .text_sm().pt(px(1.0))
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .text_color(rgb(0xb4b4c2)),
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
                        .text_sm().pt(px(1.0))
                        .whitespace_nowrap()
                        .text_color(rgb(0xe6e6ea)),
                    ),
            )
            .child(
                view()
                    .w_full()
                    .min_h(px(24.0))
                    .flex_shrink_0()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .child(
                        text(move || tr(lang.get().as_str(), "延迟（接收端）", "Latency (receiver)"))
                            .text_sm().pt(px(1.0))
                            .whitespace_nowrap()
                            .flex_shrink_0()
                            .text_color(rgb(0xb4b4c2)),
                    )
                    .child(
                        text(move || match tx_peer_total.get() {
                            Some(ms) => format!("{ms} ms"),
                            None => "—".to_string(),
                        })
                        .text_sm().pt(px(1.0))
                        .whitespace_nowrap()
                        .text_color(rgb(0xe6e6ea)),
                    ),
            )
            .child(
                text(move || tx_note.get())
                    .text_sm().pt(px(1.0))
                    .flex_shrink_0()
                    .text_color(rgb(0x34d399)),
            )
            .child(
                text(move || tx_error.get())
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
                                                tr(lang.get().as_str(), "发送端", "Sender")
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
                                                "发送端配置 · 通过本地 Unix socket 控制 krdp-audio-relayd",
                                                "Control krdp-audio-relayd over a local Unix socket",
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
                                        sender_autostart.set(
                                            krdp_audio_relay_core::autostart::is_enabled(
                                                SEND_AUTOSTART_ID,
                                            ),
                                        );
                                        daemon_autostart.set(daemon_autostart_enabled());
                                        settings_error.set(String::new());
                                    })),
                            ),
                    )
                    .child(sender_card)
                    .child(
                        text(move || {
                            tr(
                                lang.get().as_str(),
                                "提示：把要转发的声音路由到虚拟输出设备「KRdp Audio Relay (Remote)」；带 ? 项可悬停看说明。",
                                "Tip: route audio to \"KRdp Audio Relay (Remote)\". Hover ? for setting help.",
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
            sender_autostart,
            daemon_autostart,
            settings_error,
            "发送端配置 GUI",
            "Sender config GUI",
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

    // The layout is designed for 660×660; prevent the compositor from letting
    // the user shrink it smaller (which clips labels/footer). It can still be
    // enlarged freely.
    let mut attrs = WindowAttributes::default();
    attrs.close_on_press = Some(false);
    attrs.min_size = Some(Some(size(px(660.0), px(700.0))));

    app_window()
        .id("main")
        .title(move || {
            format!(
                "KRdp Audio Relay · {}",
                tr(lang.get().as_str(), "发送端", "Sender")
            )
        })
        .attributes(attrs)
        .open(shown)
        .on_close_press(move |_| shown.set(false))
        .content(content)
}
