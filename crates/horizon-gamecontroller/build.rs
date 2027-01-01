fn main() {
    println!("cargo:rerun-if-changed=src/screen_recording_ios.m");
    println!("cargo:rerun-if-changed=src/hrz_lobby_ios.m");
    println!("cargo:rerun-if-changed=src/hrz_lobby_art.h");
    if std::env::var("CARGO_CFG_TARGET_OS").ok().as_deref() != Some("ios") {
        return;
    }

    cc::Build::new()
        .file("src/screen_recording_ios.m")
        .file("src/hrz_lobby_ios.m")
        .flag("-fobjc-arc")
        .flag("-fblocks")
        .compile("horizon_screen_recording_ios");

    for framework in ["AVFoundation", "AudioToolbox", "CoreMedia", "CoreVideo", "ReplayKit", "UIKit", "SceneKit"] {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
}
