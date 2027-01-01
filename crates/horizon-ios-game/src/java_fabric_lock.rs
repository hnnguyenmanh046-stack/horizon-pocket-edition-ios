//! In-process coordination between Fabric startup and launcher JAR edits.
//! Does not block changes made through Files or another process.
use std::sync::Mutex;

pub(crate) struct JarGate(Mutex<bool>);
impl JarGate {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(false))
    }
    /// Wait for any active launcher edit, then block new launcher edits.
    pub(crate) fn begin(&self) -> bool {
        let mut locked = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *locked {
            false
        } else {
            *locked = true;
            true
        }
    }
    /// Only when no usable JVM was created or its startup failed.
    pub(crate) fn release(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = false;
    }
    pub(crate) fn edit<T>(&self, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        let locked = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if *locked {
            return Err(
                "Đang thử Fabric hoặc Java đang chạy; mở lại ứng dụng để thay đổi JAR".into(),
            );
        }
        let result = f();
        drop(locked); // Hold the mutex until the edit completes.
        result
    }
}
pub(crate) static JARS: JarGate = JarGate::new();

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn start_blocks_edits_until_release() {
        let g = JarGate::new();
        assert_eq!(g.edit(|| Ok(7)).unwrap(), 7);
        assert!(g.begin());
        assert!(!g.begin());
        assert!(g.edit(|| Ok(7)).is_err());
        g.release();
        assert!(g.edit(|| Ok(9)).is_ok());
    }
    #[test]
    fn start_waits_for_in_progress_edit() {
        use std::sync::{mpsc, Arc};
        let g = Arc::new(JarGate::new());
        let (entered_rx, entered_tx) = (mpsc::channel::<()>(), mpsc::channel::<()>());
        let (signal, wait) = (entered_rx.0, entered_rx.1);
        let (release, wait_release) = (entered_tx.0, entered_tx.1);
        let editor = {
            let g = g.clone();
            std::thread::spawn(move || {
                g.edit(|| {
                    signal.send(()).unwrap();
                    wait_release.recv().unwrap();
                    Ok(())
                })
                .unwrap()
            })
        };
        wait.recv().unwrap();
        let (done_tx, done_rx) = mpsc::channel();
        let starter = {
            let g = g.clone();
            std::thread::spawn(move || done_tx.send(g.begin()).unwrap())
        };
        assert!(done_rx.try_recv().is_err());
        release.send(()).unwrap();
        editor.join().unwrap();
        assert!(done_rx.recv().unwrap());
        starter.join().unwrap();
        assert!(g.edit(|| Ok(())).is_err());
    }
}
