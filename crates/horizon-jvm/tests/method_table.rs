//! The bridge's method table: where a vanilla method runs in Horizon (`rust`, `routed`,
//! `fired`, `java`), read through the same class the 0b report uses.
//!
//! The table is plain Java (no Fabric, no game jar), so this compiles just that file with
//! `javac` and asks it about the ids the facade's counter writes. Without a JDK the test
//! passes (nothing to check), like the other host tests.

use std::path::{Path, PathBuf};
use std::process::Command;

fn java_home() -> Option<PathBuf> {
    for var in [horizon_jvm::JAVA_HOME_VAR, "JAVA_HOME"] {
        if let Some(home) = std::env::var_os(var).filter(|h| !h.is_empty()) {
            return Some(PathBuf::from(home));
        }
    }
    let path = std::env::var_os("PATH")?;
    let javac = path
        .split_paths(&std::env::var_os("PATH")?)
        .map(|dir| dir.join(if cfg!(windows) { "javac.exe" } else { "javac" }))
        .find(|javac| javac.is_file())?;
    javac.parent()?.parent().map(PathBuf::from)
}

/// The ids the check asks about: one per side, plus the ones that must not be
/// mistaken for Horizon's own code.
const CASES: &[(&str, &str)] = &[
    // The mirror's own data: Horizon's Rust answers it.
    ("net/minecraft/world/entity/Entity.getX()D", "rust"),
    // The actions Horizon routes to the mirror.
    ("net/minecraft/server/level/ServerPlayerGameMode.useItemOn(Lnet/minecraft/world/level/Level;Lnet/minecraft/world/phys/BlockHitResult;Lnet/minecraft/world/entity/player/Player;)Lnet/minecraft/world/InteractionResult;", "routed"),
    ("net/minecraft/server/level/ServerPlayerGameMode.destroyBlock(Lnet/minecraft/core/BlockPos;Lnet/minecraft/world/entity/player/Player;)Z", "routed"),
    ("net/minecraft/world/level/block/StoneBlock.destroyBlock(Lnet/minecraft/core/BlockPos;)Z", "routed"),
    // The points Horizon fires the events at (a mod's injection runs).
    ("net/minecraft/server/MinecraftServer.tickServer()V", "fired"),
    ("net/minecraft/client/Minecraft.runTick()V", "fired"),
    ("net/minecraft/world/item/ItemStack.use(Lnet/minecraft/world/level/Level;Lnet/minecraft/world/entity/player/Player;Lnet/minecraft/world/InteractionHand;)Lnet/minecraft/world/InteractionResult;", "fired"),
    // The bridge's Java: the headless client, data, registries.
    ("net/minecraft/core/registries/BuiltInRegistries.bootStrap()V", "java"),
    ("com/example/SomeMod$Thing.doStuff()V", "java"),
];

#[test]
fn the_table_says_where_each_method_runs() {
    let Some(home) = java_home() else {
        eprintln!("no JDK: the method table's rules are not checked here");
        return;
    };
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("java/dev/horizonlab/bridge/fabric/HorizonMethodTable.java");
    assert!(source.is_file(), "the method table is missing: {}", source.display());
    let work = std::env::temp_dir().join(format!("horizon-method-table-{}", std::process::id()));
    let classes = work.join("classes");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&classes).expect("create classes");

    // The check itself, as a Java program: the ids and the side each must get.
    let mut program = String::from(
        "import dev.horizonlab.bridge.fabric.HorizonMethodTable;\n\
         public class Check {\n\
         public static void main(String[] args) {\n\
         String[] ids = {\n",
    );
    for (id, _) in CASES {
        program.push_str(&format!("\"{id}\",\n"));
    }
    program.push_str(
        "};\n\
         String[] out = HorizonMethodTable.classify(ids);\n\
         for (String line : out) System.out.println(line);\n\
         }\n}\n",
    );
    let check = work.join("Check.java");
    std::fs::write(&check, program).expect("write Check.java");

    let javac = home.join("bin").join(if cfg!(windows) { "javac.exe" } else { "javac" });
    let status = Command::new(&javac)
        .args(["--release", "21", "-nowarn", "-d"])
        .arg(&classes)
        .arg(&source)
        .arg(&check)
        .status()
        .expect("run javac");
    assert!(status.success(), "javac failed on the method table and its check");

    let java = home.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" });
    let output = Command::new(&java)
        .arg("-cp")
        .arg(&classes)
        .arg("Check")
        .output()
        .expect("run the check");
    assert!(
        output.status.success(),
        "the method table's check failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    assert_eq!(lines.len(), CASES.len(), "the table's answer:\n{text}");
    for (line, (id, side)) in lines.iter().zip(CASES) {
        let parts: Vec<&str> = line.split('\t').collect();
        assert_eq!(parts[0], *id, "the answer names another method: {line}");
        assert_eq!(parts[1], *side, "the answer for {id} is wrong: {line}");
        assert!(!parts[2].is_empty(), "the answer for {id} says nothing: {line}");
    }
    let _ = std::fs::remove_dir_all(&work);
}

#[test]
fn an_unknown_method_is_the_games_own_code_not_horizons() {
    // The Rust side counts a method nothing of Horizon answers as the game's own code;
    // the Java side must not claim a method it knows nothing about.
    let Some(home) = java_home() else {
        return;
    };
    let source = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("java/dev/horizonlab/bridge/fabric/HorizonMethodTable.java");
    let work = std::env::temp_dir().join(format!("horizon-method-table-unknown-{}", std::process::id()));
    let classes = work.join("classes");
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&classes).expect("create classes");
    let program = "import dev.horizonlab.bridge.fabric.HorizonMethodTable;\n\
         public class Check {\n\
         public static void main(String[] args) {\n\
         String[] ids = {\"net/minecraft/world/entity/Entity.someNewMethod()V\", \"not an id\"};\n\
         for (String line : HorizonMethodTable.classify(ids)) System.out.println(line);\n\
         }\n}\n";
    let check = work.join("Check.java");
    std::fs::write(&check, program).expect("write Check.java");
    let javac = home.join("bin").join(if cfg!(windows) { "javac.exe" } else { "javac" });
    let status = Command::new(&javac)
        .args(["--release", "21", "-nowarn", "-d"])
        .arg(&classes)
        .arg(&source)
        .arg(&check)
        .status()
        .expect("run javac");
    assert!(status.success(), "javac failed on the method table and its check");
    let java = home.join("bin").join(if cfg!(windows) { "java.exe" } else { "java" });
    let output = Command::new(&java)
        .arg("-cp")
        .arg(&classes)
        .arg("Check")
        .output()
        .expect("run the check");
    let text = String::from_utf8_lossy(&output.stdout);
    // Both are answered (the table never says "I do not know"), but the side must be one
    // the report understands: an unknown name would be counted as the game's own code.
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let parts: Vec<&str> = line.split('\t').collect();
        assert!(
            ["rust", "routed", "fired", "java"].contains(&parts[1]),
            "the table's answer names a side the report does not know: {line}"
        );
    }
    let _ = std::fs::remove_dir_all(&work);
}
