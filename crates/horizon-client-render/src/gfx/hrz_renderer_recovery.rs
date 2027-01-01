//! Guard the next launch against an experimental iOS renderer crashing before its first frame.
//! This is not a handler for native crashes, and does not prove a frame reached the display.
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, atomic::{AtomicBool, Ordering}};

const MARKER: &str = "HRZRendererPending.enable";
static ARMED: AtomicBool = AtomicBool::new(false);
static PATH: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Start { TryExperimental, PreviousStartIncomplete }

/// A marker is kept until the first game surface present call returns. If it already
/// exists, use Metal for this launch and clear it only after Metal reaches that point.
pub(super) fn start(home: &Path) -> io::Result<Start> {
    let path = home.join(MARKER);
    let result = match OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => {
            if let Err(error) = file.write_all(b"experimental renderer start pending\n").and_then(|_| file.sync_all()) {
                let _ = fs::remove_file(&path);
                return Err(error);
            }
            Start::TryExperimental
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Start::PreviousStartIncomplete,
        Err(error) => return Err(error),
    };
    let mut saved = PATH.get_or_init(|| Mutex::new(None)).lock().unwrap_or_else(|e| e.into_inner());
    *saved = Some(path);
    ARMED.store(true, Ordering::Release);
    Ok(result)
}

/// Keep the first present on the normal thread so it can clear the marker.
pub(super) fn pending() -> bool { ARMED.load(Ordering::Acquire) }

/// Call after the surface present function returns, not on an offscreen/benchmark-only frame.
pub(super) fn first_present_returned() {
    if !ARMED.swap(false, Ordering::AcqRel) { return; }
    let Some(mutex) = PATH.get() else { return; };
    let mut path = mutex.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(path) = path.take() {
        if let Err(error) = fs::remove_file(&path) {
            if error.kind() != io::ErrorKind::NotFound {
                log::warn!("HRZ renderer: could not clear startup marker: {error}");
            }
        }
    }
}
