fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=native/voice-macos.m");
        println!("cargo:rerun-if-changed=Info.plist");
        cc::Build::new()
            .file("native/voice-macos.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("arthur_voice_macos");
        for framework in ["AppKit", "AVFoundation", "Speech"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
        // Tauri dev runs the Mach-O binary directly; the bundled app gets the
        // same microphone and speech descriptions through the bundle plist.
        // The Mac App Store build is always bundled, and App Store Connect rejects an
        // executable that carries its own Info.plist without a CFBundleIdentifier
        // (error 90049), so that build does not embed one.
        if std::env::var_os("CARGO_FEATURE_MAC_APP_STORE").is_none() {
            let info = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Info.plist");
            println!(
                "cargo:rustc-link-arg-bin=arthur=-Wl,-sectcreate,__TEXT,__info_plist,{}",
                info.display()
            );
        }
    }
    // Android 15+ devices may use 16 KB memory pages and Google Play requires 16 KB
    // aligned native libraries; NDK r27 links with 4 KB alignment by default.
    // Emitted here (not via rustflags) so it holds however the Tauri CLI sets RUSTFLAGS.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("android") {
        println!("cargo:rustc-link-arg-cdylib=-Wl,-z,max-page-size=16384");
    }
    tauri_build::build()
}
