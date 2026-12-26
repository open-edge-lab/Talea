//! Avvio di un programma, che chiudendo Talea non deve restare a metà.
//!
//! Su Windows un programma nasce sospeso: riparte dopo che lo si è legato a Talea, per poterlo chiudere insieme a
//! ciò che avvia. Se Talea finisse proprio in quell'istante resterebbe fermo per sempre, e la cartella del
//! repository risulterebbe in uso fino al prossimo riavvio.

use std::io;
use std::sync::{PoisonError, RwLock};

/// Vero quando Talea si sta chiudendo.
#[derive(Debug, Default)]
pub struct Starting(RwLock<bool>);

static OF_THIS_PROCESS: Starting = Starting(RwLock::new(false));

impl Starting {
    /// Avvia un programma, se Talea non si sta chiudendo.
    fn start<T>(&self, start: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        // Molti possono avviarsi insieme: aspetta solo chi chiude.
        let is_closing = self.0.read().unwrap_or_else(PoisonError::into_inner);
        if *is_closing {
            return Err(io::Error::other("Talea is closing"));
        }
        start()
    }

    /// Aspetta i programmi che stanno partendo, e non ne lascia partire altri.
    fn stop(&self) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = true;
    }
}

pub fn start<T>(start: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
    OF_THIS_PROCESS.start(start)
}

/// Ultima cosa da fare prima di chiudere Talea, quando le modifiche in corso sono finite.
pub fn stop_starting_programs() {
    OF_THIS_PROCESS.stop();
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::Starting;

    #[test]
    fn closing_waits_for_programs_being_started() {
        let starting = Arc::new(Starting::default());
        let has_started = Arc::new(AtomicBool::new(false));
        let (began, begins) = std::sync::mpsc::channel();
        let program = std::thread::spawn({
            let (starting, has_started) = (Arc::clone(&starting), Arc::clone(&has_started));
            move || {
                starting.start(|| {
                    began.send(()).unwrap();
                    std::thread::sleep(Duration::from_millis(100));
                    has_started.store(true, Ordering::SeqCst);
                    Ok(())
                })
            }
        });
        begins.recv().unwrap();
        starting.stop();
        assert!(has_started.load(Ordering::SeqCst));
        program.join().unwrap().unwrap();
        // Dopo non parte più nulla.
        starting.start(|| Ok(())).unwrap_err();
    }
}
