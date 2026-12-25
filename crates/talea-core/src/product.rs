//! Nome, porta e cartelle del prodotto: l'unico punto da toccare per cambiarli.

/// Nome mostrato all'utente e usato per le cartelle dei dati.
pub const NAME: &str = "Talea";

/// Nome dell'eseguibile da riga di comando.
pub const COMMAND: &str = "talea";

/// Versione del prodotto, uguale per tutti i crate del workspace.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Porta del servizio web locale.
pub const DEFAULT_PORT: u16 = 7420;

/// Variabile d'ambiente che sposta la cartella dei dati, usata anche dalle prove automatiche.
pub const HOME_VARIABLE: &str = "TALEA_HOME";
