//! Robustezza dei thread di lavoro: un errore imprevisto (panic) in un thread non deve chiudere
//! tutto l'agent. Il thread viene riavviato dopo una breve pausa e l'errore finisce nel file
//! di log %APPDATA%\DeskPanelMP157\agent.log.

use std::io::Write;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Lock che non va in panico se un altro thread e' morto tenendolo (mutex "avvelenato"):
/// i dati protetti sono semplici copie di stato, si continua con l'ultimo valore.
pub trait LockExt<T> {
    fn lock_ok(&self) -> MutexGuard<'_, T>;
}

impl<T> LockExt<T> for Mutex<T> {
    fn lock_ok(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Aggiunge una riga al log dell'agent (il file resta sotto ~256 KB)
pub fn log_line(msg: &str) {
    let path = crate::config::config_dir().join("agent.log");
    if std::fs::metadata(&path).map(|m| m.len() > 256 * 1024).unwrap_or(false) {
        let _ = std::fs::rename(&path, path.with_extension("log.old"));
    }
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "[{}] v{} {}", ts, env!("CARGO_PKG_VERSION"), msg);
    }
}

/// Scrive nel log ogni panic, con il thread e il punto del codice
pub fn install_panic_log() {
    panic::set_hook(Box::new(|info| {
        let name = thread::current().name().unwrap_or("?").to_string();
        log_line(&format!("PANIC nel thread '{}': {}", name, info));
    }));
}

/// Avvia un thread che esegue `body` e, se va in panico, lo riavvia dopo 2 secondi.
/// `body` di solito contiene il ciclo infinito del thread.
pub fn spawn_supervised<F>(name: &str, body: F)
where
    F: Fn() + Send + 'static,
{
    let name_owned = name.to_string();
    let _ = thread::Builder::new().name(name_owned.clone()).spawn(move || loop {
        match panic::catch_unwind(AssertUnwindSafe(&body)) {
            Ok(()) => break, // uscita normale
            Err(_) => {
                log_line(&format!("thread '{}' riavviato dopo un errore", name_owned));
                thread::sleep(Duration::from_secs(2));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;

    #[test]
    fn thread_restarted_after_panic() {
        let runs = Arc::new(AtomicU32::new(0));
        let r = Arc::clone(&runs);
        spawn_supervised("test", move || {
            if r.fetch_add(1, Ordering::SeqCst) == 0 {
                panic!("errore di prova");
            }
        });
        thread::sleep(Duration::from_millis(2600));
        assert_eq!(runs.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn poisoned_lock_still_usable() {
        let m = Arc::new(Mutex::new(5));
        let m2 = Arc::clone(&m);
        let _ = thread::spawn(move || {
            let _g = m2.lock().unwrap();
            panic!("muore tenendo il lock");
        })
        .join();
        assert!(m.lock().is_err());
        assert_eq!(*m.lock_ok(), 5);
    }
}
