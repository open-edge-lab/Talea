//! Cambiare lo stage solo se tutto è ancora come ci si aspetta.
//!
//! Fra l'ultimo controllo e il momento in cui un comando parte passano decine di millisecondi: dal terminale può essere
//! appena cominciato un altro conflitto sullo stesso file, e scriverci sopra lo farebbe sembrare risolto. Alcuni
//! comandi però prenotano lo stage appena partiti, e solo dopo leggono che cosa fare: da lì in poi nessun altro lo può
//! cambiare.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use talea_core::RepositoryLayout;
use tokio::sync::oneshot;

use super::Change;
use crate::error::GitError;
use crate::process::{Gate, MORE_THAN_A_PIPE};
use crate::runner::ChangingGit;
use crate::runner::answer::Answer;
use crate::runner::locks::index_lock;
use crate::runner::protections::unpredictable_name;

/// Cambia delle voci dello stage come dice `decide`, che si chiede quando nessun altro le può più cambiare: ciò che
/// legge vale fino alla fine. Se fallisce lo stage resta com'è.
///
/// La richiesta ha la forma di `git update-index -z --index-info`. Se lo stage è di qualcun altro la risposta è
/// [`GitError::Busy`], ma `decide` può essere già stato chiesto: vedi [`Reservation`]. `id_length` è la lunghezza di un
/// identificatore.
pub(crate) async fn change_entries(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    id_length: usize,
    decide: impl AsyncFnOnce(Reservation) -> Result<Vec<u8>, GitError>,
) -> Result<(), GitError> {
    let change = git.change(repository, "update-index", ["-z", "--index-info"]);
    let lock = index_lock(repository);
    let decide = async { decide(Reservation::find(lock)?).await };
    change.deciding(nothing_to_remove(id_length), decide).await
}

/// Lo stage, mentre `git update-index` aspetta di sapere che cosa cambiare.
///
/// Quando legge ha già provato a prenotarselo, ma se non c'è riuscito lo dice solo alla fine. Lo stage è al sicuro in
/// ogni caso. Un file cambiato intanto nella cartella, invece, lo vedrebbe chi se l'è prenotato davvero.
#[derive(Debug)]
pub(crate) struct Reservation {
    lock: PathBuf,
    since: SystemTime,
}

impl Reservation {
    fn find(lock: PathBuf) -> Result<Self, GitError> {
        match reserved_since(&lock) {
            Some(since) => Ok(Self { lock, since }),
            None => Err(GitError::Busy { lock }),
        }
    }

    /// Da chiamare subito prima di cambiare un file. Fallisce se la prenotazione è di qualcun altro.
    pub(crate) fn confirm(&self) -> Result<(), GitError> {
        if reserved_since(&self.lock) == Some(self.since) {
            return Ok(());
        }
        let lock = self.lock.clone();
        Err(GitError::Busy { lock })
    }
}

/// La prenotazione di `update-index` resta vuota fino alla fine. Quella di un commit fermo in un hook no.
fn reserved_since(lock: &Path) -> Option<SystemTime> {
    let found = lock.symlink_metadata().ok()?;
    let is_empty = found.is_file() && found.len() == 0;
    found.modified().ok().filter(|_| is_empty)
}

/// Voci da togliere che non ci sono: git le accetta, e lo stage resta com'è.
fn nothing_to_remove(id_length: usize) -> Vec<u8> {
    let id = "0".repeat(id_length);
    // Nessun file può avere un nome così lungo.
    let name = format!("{}{}", unpredictable_name(), "-".repeat(4000));
    let entry = format!("0 {id}\t{name}\0");
    entry
        .repeat(MORE_THAN_A_PIPE / entry.len() + 1)
        .into_bytes()
}

/// Divide un elenco di file: senza la seconda parte l'ultimo nome non esiste, e `git add` si rifiuta senza cambiare nulla.
/// Vale dovunque l'elenco si interrompa, anche se Talea viene chiusa proprio allora.
fn unfinished(files: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let folder = format!("stopped-by-talea-{}/", unpredictable_name());
    let same_folder = b"./".repeat(MORE_THAN_A_PIPE / 2);
    let first = files.split(|byte| *byte == 0).next().unwrap_or_default();
    (
        [files, b"\0", folder.as_bytes(), &same_folder].concat(),
        [b"../", first, b"\0"].concat(),
    )
}

impl Change<'_> {
    /// Esegue `git add` sui suoi file se `check` riesce, guardando quando nessun altro può più cambiare lo stage. Se in
    /// quel momento è di qualcun altro `git add` finisce subito, e `check` non parte.
    pub(crate) async fn run_if(
        self,
        check: impl Future<Output = Result<(), GitError>>,
    ) -> Result<(), GitError> {
        let (files, end) = unfinished(&self.input);
        let lock = index_lock(self.repository);
        let decide = async {
            // `git add` si prenota lo stage prima di leggere i nomi. Se un giorno non fosse più così, qui si noterebbe.
            let reservation = Reservation::find(lock)?;
            check.await?;
            reservation.confirm()?;
            Ok(end)
        };
        self.deciding(files, decide).await
    }

    /// Avvia il comando, gli consegna `preamble`, e poi ciò che risponde `decide`.
    async fn deciding(
        mut self,
        preamble: Vec<u8>,
        decide: impl Future<Output = Result<Vec<u8>, GitError>>,
    ) -> Result<(), GitError> {
        let (command, lock) = (self.command, index_lock(self.repository));
        let (received, is_received) = oneshot::channel();
        let (answer, rest) = oneshot::channel();
        self.gate = Some(Gate {
            preamble,
            received,
            rest,
        });
        // In un'allocazione a sé: è grande, e contiene anche le letture di chi decide.
        let mut running = Box::pin(self.answer());
        let decided = tokio::select! {
            biased;
            // Non è partito, o ha finito senza aspettare: di solito perché lo stage è di qualcun altro.
            ended = &mut running => return judge(ended?, command, lock),
            decided = async {
                if is_received.await.is_err() {
                    // Non sta leggendo: sta per finire.
                    std::future::pending::<()>().await;
                }
                decide.await
            } => decided,
        };
        match decided {
            Ok(rest) => {
                // Se intanto è finito, lo dice la sua risposta.
                let _ = answer.send(rest);
                judge(running.await?, command, lock)
            }
            Err(error) => {
                // Per git il testo finisce qui. Senza dirglielo aspetterebbe per sempre, con lo stage prenotato.
                drop(answer);
                let _ = running.await;
                Err(error)
            }
        }
    }
}

fn judge(answer: Answer, command: &str, lock: PathBuf) -> Result<(), GitError> {
    if answer.exit_code == Some(0) {
        Ok(())
    } else if answer.is_about_a_busy_stage() {
        Err(GitError::Busy { lock })
    } else {
        Err(answer.into_failure(command))
    }
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::time::{Duration, SystemTime};

    use super::{Reservation, unfinished};

    /// `.` vorrebbe dire tutto, e il nome di una cartella vera tutto ciò che contiene.
    #[test]
    fn an_unfinished_list_ends_with_a_name_that_does_not_exist() {
        let (files, end) = unfinished(b"src/a.txt\0b.txt");
        let last = files.rsplit(|byte| *byte == 0).next().unwrap();
        assert!(last.starts_with(b"stopped-by-talea-"));
        let whole = String::from_utf8([files, end].concat()).unwrap();
        let mut names = whole.split_terminator('\0');
        assert_eq!(names.next(), Some("src/a.txt"));
        assert_eq!(names.next(), Some("b.txt"));
        // Finito, è di nuovo il primo file.
        let mut place = Vec::new();
        for part in names.next().unwrap().split('/') {
            match part {
                "." => {}
                ".." => drop(place.pop()),
                name => place.push(name),
            }
        }
        assert_eq!(place.join("/"), "src/a.txt");
        assert_eq!(names.next(), None);
    }

    #[test]
    fn a_reservation_of_somebody_else_is_recognised() {
        let folder = tempfile::tempdir().unwrap();
        let lock = folder.path().join("index.lock");
        assert!(Reservation::find(lock.clone()).is_err());
        File::create(&lock).unwrap();
        let reservation = Reservation::find(lock.clone()).unwrap();
        reservation.confirm().unwrap();
        // Un commit ci ha scritto il suo stage, e aspetta un hook.
        std::fs::write(&lock, "DIRC").unwrap();
        assert!(reservation.confirm().is_err());
        assert!(Reservation::find(lock.clone()).is_err());
        // Ha finito, e subito dopo se l'è preso un altro.
        let later = File::create(&lock).unwrap();
        let at = SystemTime::now() + Duration::from_secs(1);
        later.set_modified(at).unwrap();
        assert!(reservation.confirm().is_err());
        std::fs::remove_file(&lock).unwrap();
        assert!(reservation.confirm().is_err());
    }
}
