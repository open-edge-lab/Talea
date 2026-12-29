//! Chi apre una pagina del sito di un servizio.

use std::io;
use std::sync::{Arc, Mutex, PoisonError};

use talea_core::{ErrorCode, OperationError};

#[derive(Debug, Clone)]
pub enum Browser {
    /// Quello predefinito di questo computer.
    System,
    /// Nessuno: gli indirizzi si ricordano soltanto, per le prove automatiche.
    Memory(Arc<Mutex<Vec<String>>>),
}

impl Browser {
    /// Apre un indirizzo composto da Talea. Uno che arriva da fuori non va mai aperto così com'è.
    pub async fn open(&self, address: String) -> Result<(), OperationError> {
        match self {
            // Il sistema può metterci un po' a trovarlo: fuori dai thread asincroni.
            Self::System => {
                let opened = tokio::task::spawn_blocking(|| open::that_detached(address)).await;
                let opened = opened.map_err(io::Error::other).flatten();
                opened.map_err(|error| {
                    let detail = format!("the browser could not be started: {error}");
                    OperationError::new(ErrorCode::BrowserNotOpened, detail)
                })
            }
            Self::Memory(opened) => {
                let mut opened = opened.lock().unwrap_or_else(PoisonError::into_inner);
                opened.push(address);
                Ok(())
            }
        }
    }
}
