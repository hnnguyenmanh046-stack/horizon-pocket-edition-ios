// The static iOS JVM resolves its jimage and Java native entry points with dlsym.
// Apply these flags to the final executable, not the horizon-jvm library: otherwise
// dead stripping can remove archive members that have no ordinary direct references.
fn main() {
    let ios = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios");
    let jvm = std::env::var_os("CARGO_FEATURE_JAVA_BRIDGE_PROBE").is_some()
        || std::env::var_os("CARGO_FEATURE_JAVA_FABRIC_EXPERIMENTAL").is_some();
    if ios && jvm {
        println!("cargo:rustc-link-arg-bin=horizon-ios-game=-Wl,-export_dynamic");
        for name in ["JIMAGE_Open", "JIMAGE_Close", "JIMAGE_FindResource", "JIMAGE_GetResource"] {
            println!("cargo:rustc-link-arg-bin=horizon-ios-game=-Wl,-u,_{name}");
        }
    }
}
