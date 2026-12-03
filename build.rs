fn main() {
    // Embeds assets/app.manifest: modern-looking controls (Common Controls v6),
    // per-monitor DPI awareness, UTF-8 code page. No rc.exe/windres needed.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_manifest::embed_manifest_file("assets/app.manifest").expect("unable to embed app.manifest");
    }
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=build.rs");
}
