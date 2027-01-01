//! Starling on iOS (this port): the app's program. UIKit makes one event loop a process, here,
//! and what runs in it is the game Starling's own start makes (`horizon_client::entry::start`,
//! handed over by `horizon_client::ios::take_game`), every callback on a 64 MiB stack: iOS gives
//! its main thread 1 MB, and the game goes deeper than that (the desktop links its main thread
//! with 8 MB; Horizon Android's iOS port crashed at Play without it).
//!
//! The game folder is the app's Documents, which the Files app shows as "Starling", as Android's
//! is `Starling` in shared storage; the private files (the prepared resources, caches, the import
//! inbox, `horizon-args.txt`) are in Library/Application Support/Starling, as Android's are in
//! the app's own files.
#[cfg(target_os = "ios")]
mod app;
#[cfg(target_os = "ios")]
mod built_mods;
#[cfg(target_os = "ios")]
mod dns;
#[cfg(target_os = "ios")]
mod account_skin_preview;
#[cfg(target_os = "ios")]
mod launcher_account;
#[cfg(target_os = "ios")]
mod launcher_content;
#[cfg(target_os = "ios")]
mod launcher_skin;
#[cfg(target_os = "ios")]
mod launcher_import;
#[cfg(target_os = "ios")]
mod modrinth_catalog;
#[cfg(target_os = "ios")]
mod modrinth_install;
#[cfg(all(target_os = "ios", feature = "java-mod-diagnostics"))]
mod java_diagnostics;
#[cfg(all(target_os = "ios", feature = "java-mod-diagnostics"))]
mod java_mod_switch;
#[cfg(all(target_os = "ios", feature = "java-mod-diagnostics"))]
mod java_mod_manager;
#[cfg(all(target_os = "ios", feature = "java-mod-diagnostics"))]
mod java_bridge_log;
#[cfg(all(target_os = "ios", feature = "java-mod-diagnostics"))]
mod java_temp;
#[cfg(all(target_os = "ios", feature = "java-bridge-probe", feature = "java-fabric-experimental"))]
compile_error!("java-bridge-probe and java-fabric-experimental cannot run in the same process");
#[cfg(all(target_os = "ios", feature = "java-bridge-probe"))]
mod java_bridge_probe;
#[cfg(all(target_os = "ios", feature = "java-fabric-experimental"))]
mod java_fabric_inputs;
#[cfg(all(target_os = "ios", feature = "java-fabric-experimental"))]
mod java_fabric_lock;
#[cfg(all(target_os = "ios", feature = "java-fabric-experimental"))]
mod java_fabric_memory;
#[cfg(all(target_os = "ios", feature = "java-fabric-experimental"))]
mod java_fabric_recovery;
#[cfg(all(target_os = "ios", feature = "java-fabric-experimental"))]
mod java_fabric_launch;

fn main() {
    #[cfg(target_os = "ios")]
    app::main();
    #[cfg(not(target_os = "ios"))]
    eprintln!("horizon-ios-game is Starling's iOS app: build it for aarch64-apple-ios");
}
