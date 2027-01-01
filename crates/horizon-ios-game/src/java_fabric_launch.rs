//! Opt-in iOS Fabric startup experiment. This is NOT a complete game integration:
//! there are no game event/world hooks or verified iOS GPU path. Never enable by default.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

static SPAWNED: AtomicBool = AtomicBool::new(false);
static STATUS: std::sync::Mutex<&'static str> =
    std::sync::Mutex::new("Fabric thử nghiệm: chưa yêu cầu");

fn set_status(text: &'static str) {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner()) = text;
}
/// A coarse, non-secret status; never promises that mods or gameplay work.
pub(crate) fn status() -> &'static str {
    *STATUS.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Identity {
    Offline(String),
    Microsoft(String),
    Ely(String),
}

fn selected_identity() -> Option<Identity> {
    use horizon_client::accounts::{Provider, State};
    match horizon_client::accounts::state() {
        State::Offline => Some(Identity::Offline("Player".into())),
        State::OfflineProfile(name) if !name.is_empty() => Some(Identity::Offline(name)),
        State::SignedIn(account) => match account.provider {
            Provider::Microsoft => Some(Identity::Microsoft(account.uuid.to_ascii_lowercase().replace('-', ""))),
            Provider::Ely => Some(Identity::Ely(account.uuid.to_ascii_lowercase().replace('-', ""))),
        },
        _ => None,
    }
}

/// Called once after the game log starts, only in a separately enabled experimental build.
/// Requires explicit user opt-in and a stable selected profile. Java and downloading
/// run off the UI thread; native mods keep their existing startup path.
pub(crate) fn maybe_start(home: &Path, private: &Path) {
    let developer_override = std::env::var("HRZ_IOS_EXPERIMENTAL_FABRIC").ok().as_deref() == Some("1");
    if !developer_override && !home.join("HRZFabricExperimental.enable").is_file() {
        log::info!("Experimental iOS Fabric disabled; plain game and native mods unchanged");
        return;
    }
    let Some(owner) = selected_identity() else {
        set_status("Fabric chưa chạy: tài khoản chưa sẵn sàng; mở lại ứng dụng");
        log::warn!("Experimental Fabric not started: account is not ready");
        return;
    };
    if SPAWNED.swap(true, Ordering::SeqCst) {
        return;
    }
    set_status("Fabric thử nghiệm: đang kiểm tra và chuẩn bị");
    let (home, private) = (home.to_path_buf(), private.to_path_buf());
    let result = std::thread::Builder::new().name("iOS Fabric experiment".into())
        .stack_size(16 * 1024 * 1024).spawn(move || {
            // Waiting for a launcher import must never block the UI/event-loop thread.
            if !crate::java_fabric_lock::JARS.begin() {
                set_status("Fabric thử nghiệm: JAR đang được sử dụng");
                return;
            }
            // Persist before entering the experiment: a native abort or OS kill cannot be
            // caught by Rust. A stale marker blocks automatic retries after restart.
            if let Err(e) = crate::java_fabric_recovery::begin(&home) {
                set_status("Fabric tạm dừng: lần trước chưa hoàn tất; tắt rồi bật Fabric để thử lại");
                log::warn!("Experimental Fabric startup guard refused to start: {e}");
                crate::java_fabric_lock::JARS.release();
                return;
            }
            let result = std::panic::catch_unwind(|| start(&home, &private, &owner));
            if result.is_ok() {
                if let Err(e) = crate::java_fabric_recovery::returned(&home) {
                    log::warn!("Experimental Fabric startup marker could not be cleared: {e}");
                }
            }
            match result {
                Ok(Ok(false)) => crate::java_fabric_lock::JARS.release(), // no JARs, no VM attempt
                Ok(Ok(true)) => {}, // keep edits locked for this process; Java may load lazily
                Ok(Err(e)) => {
                    // Conservatively keep edits locked: the VM might be partly initialized.
                    set_status("Fabric thử nghiệm lỗi; xem nhật ký và mở lại ứng dụng");
                    log::error!("Experimental Fabric did not start: {e}; game integration remains incomplete");
                }
                Err(_) => {
                    horizon_jvm::clear_client_session();
                    set_status("Fabric thử nghiệm dừng đột ngột; mở lại ứng dụng");
                    log::error!("Experimental Fabric worker panicked; state is unknown");
                }
            }
        });
    if let Err(e) = result {
        // No VM was created; allow a subsequent call if thread creation itself failed.
        SPAWNED.store(false, Ordering::SeqCst);
        set_status("Fabric thử nghiệm: không tạo được luồng, xem nhật ký");
        log::error!("Experimental Fabric worker could not start: {e}");
    }
}

/// Records every outcome (scan counts, boot status, stub report, or the failure) in
/// `logs/java-bridge.log` + `logs/java-mods-status.json` before returning it unchanged.
fn start(home: &Path, private: &Path, owner: &Identity) -> Result<bool, String> {
    let result = start_inner(home, private, owner);
    match &result {
        Ok(false) => {
            crate::java_bridge_log::record_boot(home, &[], "no-enabled-jars", None, None, None)
        }
        Ok(true) => {}
        Err(error) => {
            crate::java_bridge_log::record_boot(home, &[], "error", Some(error), None, None)
        }
    }
    result
}

fn start_inner(home: &Path, private: &Path, owner: &Identity) -> Result<bool, String> {
    let mods = crate::java_diagnostics::prepare_mod_folder(home).map_err(|e| e.to_string())?;
    let jars = crate::java_mod_manager::launch_candidates(&mods).map_err(|e| e.to_string())?;
    if jars.is_empty() {
        set_status("Fabric chưa chạy: không có JAR được bật; mở lại sau khi thêm");
        log::info!("Experimental Fabric: no enabled JARs; JVM not started");
        return Ok(false);
    }
    let high_heap = PathBuf::from(home).join("HRZJavaHeap512.enable").is_file();
    // Avoid downloading a large library set when the current headroom is already too low.
    // The estimate can change; it is checked again immediately before starting the JVM.
    crate::java_fabric_memory::check(
        horizon_gamecontroller::available_memory(),
        high_heap,
    )?;
    let pins = starling_account::files::Pins::starling();
    if pins.version != "26.3" {
        return Err("experimental Fabric is limited to game 26.3".into());
    }
    let java = horizon_jvm::find_java_home()?;
    // A separate private download tree is not touched by the game preparer's cleanup.
    let root = private.join("java-fabric-experiment/minecraft");
    let work = private.join("java-fabric-experiment/bridge");
    log::warn!("Experimental Fabric: preparing game files and libraries; event hooks and graphics are incomplete; startup may fail or exhaust memory");
    let installed = starling_account::files::download(
        &starling_account::files::Sources::live(),
        &pins,
        &root,
        starling_account::files::Wanted {
            server: false,
            libraries: true,
            assets: false,
        },
        &|_| {},
        &|| selected_identity().as_ref() != Some(owner),
    )?;
    let libraries =
        crate::java_fabric_inputs::libraries(&root.join("libraries")).map_err(|e| e.to_string())?;
    let api = horizon_jvm::libs::ensure_fabric_api(&work.join("fabric-api"))?;
    if selected_identity().as_ref() != Some(owner) {
        return Err("account changed during Fabric preparation".into());
    }
    // Refuse changed inventory; this is not a filesystem transaction and cannot rule out a
    // change after the check. Mutating the folder during startup is not supported.
    if crate::java_mod_manager::launch_candidates(&mods).map_err(|e| e.to_string())? != jars {
        return Err(
            "mod file list changed during preparation; restart before trying Fabric".into(),
        );
    }
    // Preflight every jar (fabric.mod.json, nested jars, depends/breaks against 26.3 +
    // Fabric API's modules) and record it: the launcher screen and the bridge log show
    // the same reasons instead of a loader crash with no name attached.
    let provided: Vec<(String, String)> = [
        horizon_jvm::modload::provided_basics(&pins.version),
        horizon_jvm::modload::nested_provided(&api),
        vec![(
            "fabric-api".to_string(),
            std::fs::read(&api)
                .map(|bytes| {
                    horizon_jvm::modload::read_meta(&bytes)
                        .map(|meta| meta.version)
                        .unwrap_or_default()
                })
                .unwrap_or_default(),
        )],
    ]
    .concat();
    let scans = horizon_jvm::modload::scan_jars(&jars, &provided);
    crate::java_bridge_log::record_scan(home, &scans, "pre-boot");
    // Fabric reads the mods folder itself, so a jar to skip (unreadable as a mod, or
    // heavy on a low-memory phone when the user asked to skip those) needs a staging
    // folder without it; the user's folder is never modified here.
    let disable_heavy = home.join("HRZJavaDisableHeavy.enable").is_file();
    let excluded: std::collections::BTreeSet<String> = scans
        .iter()
        .filter(|scan| {
            matches!(scan.status, horizon_jvm::modload::Status::InvalidJar(_))
                || (disable_heavy && scan.heavy)
        })
        .map(|scan| scan.file.clone())
        .collect();
    let (jars, mods) = if excluded.is_empty() {
        (jars, mods)
    } else {
        let staging = private.join("java-fabric-experiment/mods-staging");
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging).map_err(|e| format!("staging mods: {e}"))?;
        let mut kept = Vec::new();
        for jar in &jars {
            let name = jar.file_name().ok_or("mod jar without a file name")?;
            if excluded.contains(&name.to_string_lossy().into_owned()) {
                crate::java_bridge_log::note(
                    home,
                    format!("[java-bridge] skipping {} for this boot (see status)", name.to_string_lossy()),
                );
                continue;
            }
            let dest = staging.join(name);
            if std::fs::hard_link(jar, &dest).is_err() {
                std::fs::copy(jar, &dest).map_err(|e| format!("staging {}: {e}", dest.display()))?;
            }
            kept.push(dest);
        }
        if kept.is_empty() {
            return Err("no usable mod jars left after preflight; see logs/java-bridge.log".into());
        }
        (kept, staging)
    };
    let config = horizon_jvm::Config {
        home: java,
        work,
        jars,
        class_path: Vec::new(),
        class_archive: None,
        #[cfg(target_os = "ios")]
        ios_high_heap: high_heap,
        fabric: Some(horizon_jvm::Fabric {
            game_jar: installed.client_jar,
            libraries,
            add_mods: vec![api],
            platform: true,
            mods,
            game_dir: PathBuf::from(home),
            version: pins.version,
            side: horizon_jvm::Side::Client,
        }),
    };
    // The host fixture exhausted 128 MiB; the experimental heap is 256 or 512 MiB.
    // Reject obviously low headroom, but this check cannot prevent an iOS memory kill.
    crate::java_fabric_memory::check(
        horizon_gamecontroller::available_memory(),
        high_heap,
    )?;
    // Credentials remain in memory. Mods can inspect the client session; only install trusted mods.
    // Ely tokens must never be sent to Mojang's services by the Java bridge.
    match owner {
        Identity::Offline(name) => {
            let uuid = horizon_protocol::crypto::offline_uuid(name);
            horizon_jvm::set_client_session(name, &horizon_protocol::crypto::uuid_string(uuid), "", "", "offline");
        }
        Identity::Microsoft(id) | Identity::Ely(id) => {
            let session = horizon_client::auth::current().ok_or("account session is no longer available")?;
            let is_ely = matches!(owner, Identity::Ely(_));
            if session.is_ely() != is_ely || session.expired()
                || !format!("{:032x}", session.uuid).eq_ignore_ascii_case(id)
                || selected_identity().as_ref() != Some(owner)
            {
                return Err("account session changed during Fabric preparation".into());
            }
            horizon_jvm::set_client_session(
                &session.name, &horizon_protocol::crypto::uuid_string(session.uuid),
                session.access_token(), session.xuid.as_deref().unwrap_or(""),
                if is_ely { "ely" } else { "microsoft" },
            );
        }
    }
    set_status("Fabric thử nghiệm: đang khởi động JVM và loader");
    // Heap tier from measured headroom (4 GB-class phones get 192 MiB; the 512 MiB
    // opt-in needs room): the iOS VM options read this when the JVM is created.
    let available = horizon_gamecontroller::available_memory();
    let heap_mb = horizon_jvm::ios_heap_mb(true, high_heap, available);
    // SAFETY: the JVM does not exist yet and this worker owns startup; the value is read
    // once, at VM creation, below.
    unsafe { std::env::set_var("HRZ_JAVA_HEAP_MB", heap_mb.to_string()) };
    crate::java_bridge_log::note(
        home,
        format!(
            "[java-bridge] starting JVM: heap {heap_mb} MiB, available headroom {} MiB",
            available.map(|n| n >> 20).unwrap_or(0)
        ),
    );
    let boot_started = std::time::Instant::now();
    let started = horizon_jvm::start(&config);
    horizon_jvm::clear_client_session();
    let bridge = started?;
    crate::java_bridge_log::note(
        home,
        format!("[java-bridge] JVM+Fabric start took {} ms", boot_started.elapsed().as_millis()),
    );
    let status = bridge
        .fabric_start_status()
        .unwrap_or_else(|e| format!("unavailable: {e}"));
    let stub_report = bridge.stub_report().ok().filter(|r| !r.is_empty());
    // The same calls, classified by where they run in Horizon (the 0b report).
    let classified = bridge.stub_report_classified().ok().filter(|r| !r.is_empty());
    crate::java_bridge_log::record_boot(
        home,
        bridge.mods(),
        &status,
        None,
        stub_report.as_deref(),
        classified.as_deref(),
    );
    match status.as_str() {
        "client_platform_degraded" => {
            set_status("Fabric: client chưa đầy đủ; mod chưa được xác nhận chạy")
        }
        "main_entrypoint_errors" => {
            set_status("Fabric: một số mod khởi tạo lỗi và đã bị bỏ qua để các mod khác chạy; xem nhật ký để biết mod nào")
        }
        "client_entrypoint_errors" => {
            set_status("Fabric: một số mod khởi tạo lỗi; xem nhật ký để biết mod và thư viện thiếu")
        }
        "entrypoints_completed_compatibility_unverified" => {
            set_status("Fabric: đã gọi khởi tạo; game và mod chưa được xác nhận")
        }
        _ => set_status("Fabric: có lỗi hoặc trạng thái chưa rõ; xem nhật ký"),
    }
    log::warn!("Experimental Fabric startup returned: {status}; game event hooks and graphics remain unverified; discovered mods are not necessarily usable");
    Ok(true)
}
