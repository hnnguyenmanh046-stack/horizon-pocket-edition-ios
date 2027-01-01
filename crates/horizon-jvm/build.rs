//! Builds the bridge's two jars, which `lib.rs` embeds:
//!
//! - `horizon-bridge.jar` (`java/dev/horizonlab/bridge/`): compiled by `javac` against Fabric
//!   Loader and its libraries (`fabric-libs.tsv`, downloaded once into `.local/bridge/lib/` of
//!   the checkout, or `HORIZON_BRIDGE_LIBS`), plus the service file that lets Fabric Loader find
//!   `HorizonGameProvider`.
//! - `horizon-platform.jar` (`java/platform/`, the Fabric mod `horizon`): compiled against the
//!   game itself, as `horizon-prepare --prepare` left it in `.local/minecraft/<version>/`, and
//!   Fabric API (`fabric-api.tsv`). Without a prepared game it is left empty, and the game runs
//!   Fabric with no game events for mods.
//!
//! `HORIZON_BRIDGE_PLATFORM=source` (a release build) compiles neither and reads nothing of
//! Fabric's: both jars are left empty and their sources are carried instead (`horizon-bridge-src.zip`,
//! `horizon-platform-src.zip`), built on the player's machine against the Fabric Loader, Fabric API
//! and game jar fetched or prepared there (`src/platform.rs`). The build machine then downloads,
//! reads and ships nothing of Fabric's (Loader, Mixin, Sat4j, ASM, Fabric API).
//!
//! Needs a JDK at build time (JDK 25 for Horizon; any JDK 21 or newer compiles these):
//! `JAVA_HOME`, else `javac` on the PATH. A source build needs none.

#[path = "build_ios_guard.rs"]
mod build_ios_guard;
#[path = "build_ios_link.rs"]
mod build_ios_link;
#[path = "build_ios_precompiled.rs"]
mod build_ios_precompiled;

#[allow(dead_code)]
#[path = "src/libs.rs"]
mod libs;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A javac run with its arguments in an argument file (`@file`): the class path (the game's
/// libraries, Fabric API's modules) and the sources pass Windows' 32,767-character command
/// line. Each argument quoted, with forward slashes (javac's argument files read `\` as an
/// escape inside quotes; Windows takes `/` in paths).
fn javac_run(
    javac: &Path,
    args: &[std::ffi::OsString],
    argfile: &Path,
) -> std::io::Result<std::process::ExitStatus> {
    let mut text = String::new();
    for arg in args {
        let arg = arg
            .to_string_lossy()
            .replace('\\', "/")
            .replace('"', "\\\"");
        text.push('"');
        text.push_str(&arg);
        text.push_str("\"\n");
    }
    std::fs::write(argfile, text)?;
    let mut at = std::ffi::OsString::from("@");
    at.push(argfile);
    Command::new(javac).arg(at).status()
}

fn javac() -> PathBuf {
    let name = if cfg!(windows) { "javac.exe" } else { "javac" };
    if let Some(home) = std::env::var_os("JAVA_HOME").filter(|h| !h.is_empty()) {
        let javac = Path::new(&home).join("bin").join(name);
        if javac.is_file() {
            return javac;
        }
    }
    PathBuf::from(name)
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("read java/").flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "java") {
            out.push(path);
        }
    }
}

/// The service file that lets Fabric Loader find the bridge's game provider.
const SERVICE: &str = "META-INF/services/net.fabricmc.loader.impl.game.GameProvider";
const PROVIDER: &[u8] = b"dev.horizonlab.bridge.fabric.HorizonGameProvider\n";

fn main() {
    println!("cargo:rerun-if-changed=java/dev");
    println!("cargo:rerun-if-changed=fabric-libs.tsv");
    println!("cargo:rerun-if-changed=fabric-api.tsv");
    println!("cargo:rerun-if-changed=src/libs.rs");
    println!("cargo:rerun-if-env-changed=JAVA_HOME");
    println!("cargo:rerun-if-env-changed=HORIZON_BRIDGE_LIBS");
    println!("cargo:rerun-if-env-changed=HORIZON_BRIDGE_PLATFORM");
    let manifest =
        PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    // iOS cannot spawn a compiler to produce these jars after installation.
    let ios = std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|v| v == "ios");
    let source_only = std::env::var("HORIZON_BRIDGE_PLATFORM").is_ok_and(|v| v == "source");
    println!("cargo:rerun-if-env-changed=HRZ_IOS_JVM_ARCHIVE");
    if ios {
        let archive = std::env::var_os("HRZ_IOS_JVM_ARCHIVE")
            .map(PathBuf::from).expect("HRZ_IOS_JVM_ARCHIVE must point to the iOS Zero static archive");
        let directory = build_ios_link::validate_archive(&archive).unwrap_or_else(|e| panic!("{e}"));
        println!("cargo:rerun-if-changed={}", archive.display());
        println!("cargo:rustc-link-search=native={}", directory.display());
        // The device probe used -force_load. whole-archive is the Rust equivalent on Apple.
        println!("cargo:rustc-link-lib=static:+whole-archive=webhtvjvm");
        println!("cargo:rustc-link-lib=z");
        println!("cargo:rustc-link-lib=iconv");
        println!("cargo:rustc-link-lib=c++");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }

    if ios && source_only {
        panic!("{}", build_ios_guard::validate(true, true, &out).unwrap_err());
    }
    // iOS takes explicit build-machine JAR inputs. Nothing invokes javac on device.
    if ios {
        println!("cargo:rerun-if-env-changed=HRZ_IOS_BRIDGE_JAR");
        println!("cargo:rerun-if-env-changed=HRZ_IOS_PLATFORM_JAR");
        let bridge = PathBuf::from(std::env::var_os("HRZ_IOS_BRIDGE_JAR")
            .expect("HRZ_IOS_BRIDGE_JAR must point to a precompiled bridge JAR"));
        // The platform mod (java/platform/): this tree's sources, compiled here when the
        // build machine has the game to compile against (the iOS workflow prepares the
        // game before the build), so the IPA carries this tree's mod-facing Java and not
        // an older prebuilt jar. Without a game or a JDK the precompiled jar the build
        // machine was given is used, and the build says so.
        let platform = match platform_from_source(&manifest, &out, &bridge) {
            Some(jar) => {
                println!(
                    "cargo:warning=horizon-jvm: the platform mod is compiled from this tree's \
                     sources ({})",
                    jar.display()
                );
                jar
            }
            None => PathBuf::from(std::env::var_os("HRZ_IOS_PLATFORM_JAR")
                .expect("HRZ_IOS_PLATFORM_JAR must point to a precompiled platform JAR")),
        };
        // Check actual ZIP structure and identifying entries before embedding supplied files.
        for (path, required) in [(&bridge, SERVICE), (&platform, "fabric.mod.json")] {
            let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let mut jar = zip::ZipArchive::new(file).unwrap_or_else(|e| panic!("invalid JAR {}: {e}", path.display()));
            assert!(jar.by_name(required).is_ok(), "{} missing {required}", path.display());
            println!("cargo:rerun-if-changed={}", path.display());
        }
        build_ios_precompiled::stage(&bridge, &platform, &out).unwrap_or_else(|e| panic!("{e}"));
        build_ios_guard::validate(true, false, &out).unwrap_or_else(|e| panic!("{e}"));
        return;
    }
    // A release build: only the sources, nothing of Fabric's fetched or read here.
    if source_only {
        let dev = manifest.join("java/dev");
        let mut zip = zip::ZipWriter::new(
            std::fs::File::create(out.join("horizon-bridge-src.zip")).expect("bridge sources"),
        );
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated)
            .last_modified_time(zip::DateTime::default());
        let mut all = Vec::new();
        collect(&dev, &mut all);
        all.sort();
        for file in all {
            let name = file
                .strip_prefix(&dev)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            zip.start_file(name, options).unwrap();
            zip.write_all(&std::fs::read(&file).unwrap()).unwrap();
        }
        zip.start_file(SERVICE, options).unwrap();
        zip.write_all(PROVIDER).unwrap();
        zip.finish().unwrap();
        std::fs::write(out.join("horizon-bridge.jar"), b"").unwrap();
        carry_platform_sources(&manifest.join("java/platform"), &out);
        return;
    }
    std::fs::write(out.join("horizon-bridge-src.zip"), b"").unwrap();
    let libs_dir = std::env::var_os("HORIZON_BRIDGE_LIBS")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("../../.local/bridge/lib"));
    let libs = libs::ensure(&libs_dir).unwrap_or_else(|e| {
        panic!(
            "horizon-jvm needs Fabric Loader's jars to build (feature java-mods): {e}. \
             With no network, put the files of fabric-libs.tsv in {} or set HORIZON_BRIDGE_LIBS.",
            libs_dir.display()
        )
    });

    let classes = out.join("classes");
    let _ = std::fs::remove_dir_all(&classes);
    std::fs::create_dir_all(&classes).expect("create OUT_DIR/classes");
    let mut files = Vec::new();
    sources(&manifest.join("java/dev"), &mut files);
    files.sort();
    let class_path = std::env::join_paths(&libs).expect("class path");
    let javac = javac();
    // Class files Java 21 and newer load; Horizon's players run Java 25.
    let mut args: Vec<std::ffi::OsString> = [
        "--release",
        "21",
        "-encoding",
        "UTF-8",
        "-nowarn",
        "-proc:none",
        "-cp",
    ]
    .map(Into::into)
    .into();
    args.push(class_path);
    args.push("-d".into());
    args.push(classes.clone().into());
    args.extend(files.iter().map(|f| f.clone().into_os_string()));
    let status = javac_run(&javac, &args, &out.join("javac-bridge.args")).unwrap_or_else(|e| {
        panic!(
            "horizon-jvm needs a JDK to build (feature java-mods): could not run {}: {e}. \
                 Install JDK 25 or set JAVA_HOME.",
            javac.display()
        )
    });
    assert!(
        status.success(),
        "javac failed on horizon-jvm's Java sources"
    );

    let jar = out.join("horizon-bridge.jar");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&jar).expect("create bridge jar"));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let mut class_files = Vec::new();
    collect(&classes, &mut class_files);
    class_files.sort();
    for file in class_files {
        let name = file
            .strip_prefix(&classes)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        zip.start_file(name, options).unwrap();
        zip.write_all(&std::fs::read(&file).unwrap()).unwrap();
    }
    zip.start_file(SERVICE, options).unwrap();
    zip.write_all(PROVIDER).unwrap();
    zip.finish().unwrap();

    platform(&manifest, &out, &libs, &classes, &javac, "horizon-platform.jar");
    build_ios_guard::validate(ios, false, &out).unwrap_or_else(|reason| panic!("{reason}"));
}

/// The platform mod compiled from this tree's sources, when the build machine has what
/// it needs: the prepared game (its jar and libraries), a JDK and Fabric Loader's jars.
/// None when there is no game or no compiler: the caller then uses the precompiled jar.
fn platform_from_source(manifest: &Path, out: &Path, bridge: &Path) -> Option<PathBuf> {
    let root = manifest.join("../..");
    if prepared_game(&root).is_none() {
        println!(
            "cargo:warning=horizon-jvm: no prepared game in .local/minecraft: the iOS build \
             uses the precompiled platform JAR"
        );
        return None;
    }
    let javac = javac();
    if !have_javac(&javac) {
        println!(
            "cargo:warning=horizon-jvm: no javac for the platform mod: the iOS build uses the \
             precompiled platform JAR"
        );
        return None;
    }
    let libs = libs::ensure(&root.join(".local/bridge/lib")).unwrap_or_else(|e| {
        panic!("horizon-jvm: Fabric Loader's jars are needed to compile the platform mod: {e}")
    });
    platform(
        manifest,
        out,
        &libs,
        bridge,
        &javac,
        "horizon-platform-built.jar",
    );
    Some(out.join("horizon-platform-built.jar"))
}

/// Whether a JDK's compiler is there: `javac()` names the PATH's one when JAVA_HOME is unset.
fn have_javac(javac: &Path) -> bool {
    if javac.is_file() {
        return true;
    }
    let name = javac.to_string_lossy().into_owned();
    std::env::var_os("PATH")
        .map(|path| {
            std::env::split_paths(&path).any(|dir| dir.join(&name).is_file())
        })
        .unwrap_or(false)
}

/// The prepared game of this checkout: its client jar and libraries, if prepared.
fn prepared_game(root: &Path) -> Option<(PathBuf, Vec<PathBuf>)> {
    let lock = std::fs::read_to_string(root.join("research-lock.json")).ok()?;
    // "minecraft": { "version": "26.3", ... }
    let after = &lock[lock.find("\"minecraft\"")?..];
    let after = &after[after.find("\"version\"")? + "\"version\"".len()..];
    let start = after.find('"')? + 1;
    let version = &after[start..start + after[start..].find('"')?];
    let dir = root.join(".local/minecraft").join(version);
    let jar = dir.join("jars/client.jar");
    if !jar.is_file() {
        return None;
    }
    let mut libraries = Vec::new();
    collect_ext(&dir.join("libraries/client"), "jar", &mut libraries);
    libraries.sort();
    Some((jar, libraries))
}

/// Fabric API's module jars, unpacked from its jar-in-jar into `dir` (javac can't read jars
/// inside jars).
fn fabric_api_modules(jar: &Path, dir: &Path) -> Vec<PathBuf> {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).unwrap();
    let mut archive = zip::ZipArchive::new(std::fs::File::open(jar).unwrap()).unwrap();
    let mut modules = Vec::new();
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).unwrap();
        let name = entry.name().to_string();
        if let Some(file) = name.strip_prefix("META-INF/jars/") {
            let path = dir.join(file);
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut entry, &mut bytes).unwrap();
            std::fs::write(&path, bytes).unwrap();
            modules.push(path);
        }
    }
    modules.sort();
    modules
}

/// Builds the platform mod's jar under `jar_name`, or leaves it empty when there is no
/// prepared game (the sources then travel with the binary and are built on the player's
/// machine, `src/platform.rs`). `bridge` is on the class path: the bridge's classes
/// (the compiled ones on a host build, its jar on an iOS one).
fn platform(
    manifest: &Path,
    out: &Path,
    libs: &[PathBuf],
    bridge: &Path,
    javac: &Path,
    jar_name: &str,
) {
    println!("cargo:rerun-if-changed=java/platform");
    let jar_path = out.join(jar_name);
    let root = manifest.join("../..");
    let sources_dir = manifest.join("java/platform");
    let src_path = out.join("horizon-platform-src.zip");
    // (HORIZON_BRIDGE_PLATFORM=source never comes here: `main` carries both sources.)
    let Some((game, game_libraries)) = prepared_game(&root) else {
        // No game to build against: the sources go in the binary and are built on the player's
        // machine against their own game jar (src/platform.rs).
        println!(
            "cargo:warning=horizon-jvm: no prepared game in .local/minecraft: the platform mod's \
             sources are carried and built on the player's machine at the first start."
        );
        carry_platform_sources(&sources_dir, out);
        return;
    };
    std::fs::write(&src_path, b"").unwrap();
    println!("cargo:rerun-if-changed={}", game.display());
    let fabric_api = libs::ensure_fabric_api(&root.join(".local/bridge/fabric-api"))
        .unwrap_or_else(|e| panic!("horizon-jvm's platform mod needs Fabric API to build: {e}"));
    let modules = fabric_api_modules(&fabric_api, &out.join("fabric-api-modules"));

    let mut files = Vec::new();
    collect_ext(&sources_dir, "java", &mut files);
    files.sort();
    let classes = out.join("platform-classes");
    let _ = std::fs::remove_dir_all(&classes);
    std::fs::create_dir_all(&classes).unwrap();
    let mut class_path: Vec<PathBuf> = libs.to_vec();
    class_path.push(game);
    class_path.extend(game_libraries);
    class_path.extend(modules);
    class_path.push(bridge.to_path_buf());
    let mut args: Vec<std::ffi::OsString> = [
        "--release",
        "21",
        "-encoding",
        "UTF-8",
        "-nowarn",
        "-proc:none",
        "-cp",
    ]
    .map(Into::into)
    .into();
    args.push(std::env::join_paths(&class_path).unwrap());
    args.push("-d".into());
    args.push(classes.clone().into());
    args.extend(files.iter().map(|f| f.clone().into_os_string()));
    let status = javac_run(javac, &args, &out.join("javac-platform.args")).expect("javac");
    assert!(
        status.success(),
        "javac failed on horizon-jvm's platform mod (java/platform/)"
    );

    let mut zip = zip::ZipWriter::new(std::fs::File::create(&jar_path).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let mut class_files = Vec::new();
    collect(&classes, &mut class_files);
    class_files.sort();
    for file in class_files {
        let name = file
            .strip_prefix(&classes)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        zip.start_file(name, options).unwrap();
        zip.write_all(&std::fs::read(&file).unwrap()).unwrap();
    }
    for resource in [
        "fabric.mod.json",
        "horizon-platform.mixins.json",
        "horizon-platform-mods.mixins.json",
        "horizon-icon.png",
    ] {
        zip.start_file(resource, options).unwrap();
        zip.write_all(&std::fs::read(sources_dir.join(resource)).unwrap())
            .unwrap();
    }
    zip.finish().unwrap();
}

/// The platform mod's sources in `horizon-platform-src.zip`, its jar left empty.
fn carry_platform_sources(sources_dir: &Path, out: &Path) {
    println!("cargo:rerun-if-changed=java/platform");
    let mut zip =
        zip::ZipWriter::new(std::fs::File::create(out.join("horizon-platform-src.zip")).unwrap());
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .last_modified_time(zip::DateTime::default());
    let mut all = Vec::new();
    collect(sources_dir, &mut all);
    all.sort();
    for file in all {
        let name = file
            .strip_prefix(sources_dir)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        zip.start_file(name, options).unwrap();
        zip.write_all(&std::fs::read(&file).unwrap()).unwrap();
    }
    zip.finish().unwrap();
    std::fs::write(out.join("horizon-platform.jar"), b"").unwrap();
}

fn collect_ext(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_ext(&path, ext, out);
        } else if path.extension().is_some_and(|e| e == ext) {
            out.push(path);
        }
    }
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect(&path, out);
        } else {
            out.push(path);
        }
    }
}
