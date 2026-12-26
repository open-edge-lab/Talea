//! Comandi eseguiti, per chi vuole vederli. Restano solo in memoria, e solo gli ultimi.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use talea_core::{CommandEnding, CommandOutcome, LoggedCommand, RequestId};

use super::readable::{file_names, readable};
use crate::process::ProcessError;

/// Quanti se ne ricordano fra le modifiche, e altrettanti fra le letture: queste sono molte di più, e insieme
/// farebbero sparire le altre.
const MOST_COMMANDS: usize = 500;

/// Per conto di chi si lavora.
#[derive(Debug, Clone)]
pub struct Origin {
    pub operation: &'static str,
    pub request: RequestId,
}

tokio::task_local! {
    static ORIGIN: Origin;
}

/// Esegue `work`: i comandi che avvia risultano chiesti da `origin`.
pub async fn on_behalf_of<T>(origin: Origin, work: impl Future<Output = T>) -> T {
    ORIGIN.scope(origin, work).await
}

/// Ultimi comandi eseguiti.
#[derive(Debug, Default)]
pub struct CommandLog(Mutex<Commands>);

#[derive(Debug, Default)]
struct Commands {
    changes: VecDeque<Entry>,
    readings: VecDeque<Entry>,
    /// Quanti ne sono cominciati in tutto.
    count: u64,
    /// Aumenta ogni volta che un comando comincia o finisce.
    revision: u64,
}

#[derive(Debug)]
struct Entry {
    command: LoggedCommand,
    folder: PathBuf,
    /// Revisione in cui è cambiato l'ultima volta.
    changed_at: u64,
}

/// Comando che sta per partire.
#[derive(Debug, Clone, Copy)]
pub(super) struct Starting<'a> {
    pub folder: &'a Path,
    pub command: &'static str,
    pub arguments: &'a [OsString],
    pub input: &'a [u8],
    pub is_change: bool,
}

/// Comandi cominciati o finiti da una revisione in poi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentCommands {
    /// Da indicare la prossima volta.
    pub revision: u64,
    /// Dal più vecchio.
    pub commands: Vec<LoggedCommand>,
}

impl CommandLog {
    /// Comandi eseguiti in una cartella. Con `after` a zero sono tutti quelli che si ricordano.
    pub fn read(&self, folder: &Path, after: u64) -> RecentCommands {
        let log = self.lock();
        let entries = log.changes.iter().chain(&log.readings);
        let recent = entries.filter(|entry| entry.changed_at > after && entry.folder == folder);
        let mut commands: Vec<_> = recent.map(|entry| entry.command.clone()).collect();
        commands.sort_unstable_by_key(|command| command.id);
        RecentCommands {
            revision: log.revision,
            commands,
        }
    }

    pub(super) fn start(self: &Arc<Self>, starting: Starting<'_>) -> RunningCommand {
        let Starting {
            folder,
            command,
            arguments,
            input,
            is_change,
        } = starting;
        let origin = ORIGIN.try_with(Origin::clone).ok();
        let since_1970 = SystemTime::now().duration_since(UNIX_EPOCH);
        let (arguments, files) = file_names(arguments, input);
        let mut log = self.lock();
        log.count += 1;
        log.revision += 1;
        let entry = Entry {
            command: LoggedCommand {
                id: log.count,
                operation: origin.as_ref().map(|origin| origin.operation.to_owned()),
                request: origin.map(|origin| origin.request),
                started_at: since_1970.map_or(0, milliseconds),
                arguments: [command.to_owned()].into_iter().chain(arguments).collect(),
                file_count: files.count,
                has_input: files.count == 0 && !input.is_empty(),
                files: files.first,
                is_change,
                ending: None,
            },
            folder: folder.to_owned(),
            changed_at: log.revision,
        };
        let id = entry.command.id;
        let entries = log.entries(is_change);
        if entries.len() == MOST_COMMANDS {
            entries.pop_front();
        }
        entries.push_back(entry);
        RunningCommand {
            log: Arc::clone(self),
            id,
            is_change,
            started: Instant::now(),
            ending: None,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Commands> {
        // Con il blocco attivo si toccano solo gli elenchi: dopo un panico altrove restano validi.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Commands {
    fn entries(&mut self, is_change: bool) -> &mut VecDeque<Entry> {
        if is_change {
            &mut self.changes
        } else {
            &mut self.readings
        }
    }
}

/// Comando in corso. Se viene abbandonato prima della fine, risulta fermato.
#[derive(Debug)]
pub(super) struct RunningCommand {
    log: Arc<CommandLog>,
    id: u64,
    is_change: bool,
    started: Instant,
    /// Esito e risposta, quando si sanno.
    ending: Option<(CommandOutcome, String)>,
}

impl RunningCommand {
    pub fn exited(mut self, code: Option<i32>, answer: &str) {
        self.ending = Some((CommandOutcome::Exited { code }, answer.to_owned()));
    }

    pub fn failed(mut self, error: &ProcessError) {
        if let ProcessError::Start(error) = error {
            self.ending = Some((CommandOutcome::NotStarted, error.to_string()));
        }
    }
}

impl Drop for RunningCommand {
    fn drop(&mut self) {
        let ending = self.ending.take();
        let (outcome, answer) = ending.unwrap_or((CommandOutcome::Stopped, String::new()));
        let ending = CommandEnding {
            elapsed_ms: milliseconds(self.started.elapsed()),
            outcome,
            answer: readable(&answer),
        };
        let mut log = self.log.lock();
        log.revision += 1;
        let revision = log.revision;
        // Se non c'è più, ne sono cominciati altri cinquecento.
        let mut entries = log.entries(self.is_change).iter_mut().rev();
        if let Some(entry) = entries.find(|entry| entry.command.id == self.id) {
            entry.command.ending = Some(ending);
            entry.changed_at = revision;
        }
    }
}

fn milliseconds(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
