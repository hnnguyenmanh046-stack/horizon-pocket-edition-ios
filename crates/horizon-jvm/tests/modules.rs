//! Horizon Modules framework evidence on the real 26.3 game (Java bridge):
//! boots the platform mod, calls `HorizonModules.selfTest()` through JNI, and
//! asserts that 15 modules are registered, a changed setting survives a save and
//! reload from `<gameDir>/config/horizon-modules.json`, and the bus refuses
//! dispatch when the world is not singleplayer.
//!
//! ```sh
//! HORIZON_TEST_MODS=/path/to/mods cargo test -p horizon-jvm --test modules -- --ignored --nocapture
//! ```

use std::path::{Path, PathBuf};

#[test]
#[ignore = "needs HORIZON_TEST_MODS, the prepared game (.local/minecraft) and Java 25"]
fn horizon_modules_persist_and_guard() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let home = horizon_jvm::find_java_home().expect("Java 25 (HORIZON_JAVA_HOME)");
    let work = root.join(".local/bridge");
    let source = PathBuf::from(std::env::var_os("HORIZON_TEST_MODS").expect("HORIZON_TEST_MODS"));
    let dir = std::env::temp_dir().join(format!("horizon-modules-{}-{}", std::process::id(), std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let mods = dir.join("mods-java");
    std::fs::create_dir_all(&mods).unwrap();
    std::env::set_current_dir(&dir).unwrap();
    for jar in horizon_jvm::jars(&source) {
        std::fs::copy(&jar, mods.join(jar.file_name().unwrap())).unwrap();
    }
    horizon_jvm::set_log_sink(Some(|l: &str| println!("[java] {l}")));
    let config = horizon_jvm::Config {
        home,
        work: work.clone(),
        jars: horizon_jvm::jars(&mods),
        class_path: Vec::new(),
        class_archive: None,
        fabric: Some(horizon_jvm::Fabric {
            game_jar: horizon_jvm::facade::game_jar(&root).unwrap(),
            libraries: horizon_jvm::facade::game_libraries(&root).unwrap(),
            add_mods: vec![horizon_jvm::libs::ensure_fabric_api(&work.join("fabric-api")).unwrap()],
            platform: true,
            mods: mods.clone(),
            game_dir: dir.clone(),
            version: "26.3".into(),
            side: horizon_jvm::Side::Client,
        }),
    };
    let bridge = horizon_jvm::start(&config).unwrap_or_else(|e| panic!("Fabric did not start: {e}"));
    let mut env = bridge.vm().attach_current_thread().unwrap();
    let result = env.with_local_frame(8, |env| -> jni::errors::Result<String> {
        let class = bridge.find_class(env, "dev/horizonlab/platform/modules/HorizonModules")?;
        let value = env.call_static_method(class, "selfTest", "()Ljava/lang/String;", &[])?
            .l()?;
        let text = jni::objects::JString::from(value);
        Ok(env.get_string(&text)?.into())
    }).unwrap_or_else(|e| panic!("HorizonModules.selfTest failed: {}", horizon_jvm::describe(&mut env, e)));
    println!("== MODULES-RESULT {result}");
    assert!(result.contains("modules=15"), "{result}");
    assert!(result.contains("saved=true;roundtrip=3.5"), "{result}");
    assert!(result.contains("guard=true"), "{result}");
    assert!(dir.join("config").join("horizon-modules.json").is_file(), "config was not written");
    std::fs::remove_dir_all(&dir).ok();
}
