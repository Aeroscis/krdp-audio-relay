//! Runs the sender config GUI directly on this machine's native backend (Linux only).

#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;

#[cfg(target_os = "linux")]
fn main() -> impl std::process::Termination {
    env_logger::init();
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<krdp_audio_relay_send_gui::App>()),
        platform::AppOptions {
            title: "KRdp Audio Relay Sender".to_owned(),
            app_id: "org.aeroscis.krdpaudio.sender".to_owned(),
            size: (600, 460),
            ..Default::default()
        },
    )
}

#[cfg(not(target_os = "linux"))]
compile_error!("krdp-audio-relay-send-gui is Linux-only (it configures the PipeWire/PulseAudio sender daemon)");
