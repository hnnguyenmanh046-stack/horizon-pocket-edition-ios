//! Builds the vendored Opus (`opus-c/`) into the crate: iOS has no system
//! libopus to load at runtime, so the codec travels inside the app. Fixed
//! point, as phones prefer; the sources are libopus 1.3.1, BSD-licensed
//! (NOTICE.md).
use std::path::PathBuf;

fn main() {
    let c = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("opus-c");
    let mut build = cc::Build::new();
    build
        .include(c.join("include"))
        .include(&c)
        .include(c.join("src"))
        .include(c.join("celt"))
        .include(c.join("silk"))
        .include(c.join("silk/fixed"))
        .define("OPUS_BUILD", None)
        .define("FIXED_POINT", None)
        // The temporary allocation mode stack_alloc.h demands: variable-length
        // arrays, as Opus's own builds choose on Apple platforms.
        .define("VAR_ARRAYS", None)
        .define("HAVE_LRINT", None)
        .define("HAVE_LRINTF", None)
        .warnings(false);
    for dir in ["src", "celt", "silk", "silk/fixed"] {
        for entry in std::fs::read_dir(c.join(dir)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "c") {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                // The demo and the comparator are standalone tools with a `main`.
                if name.contains("opus_demo") || name.contains("opus_compare") {
                    continue;
                }
                build.file(path);
            }
        }
    }
    build.compile("opus");
    println!("cargo:rerun-if-changed=opus-c");
}
