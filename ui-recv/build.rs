fn main() {
    // Embed the app icon into the Windows executable for plain `cargo build`
    // builds as well (NSH packaging already embeds the nsh.json icon).
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.compile().expect("failed to compile Windows icon resource");
    }
}
