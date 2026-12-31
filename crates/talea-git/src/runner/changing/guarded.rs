//! Cambiare lo stage solo se tutto è ancora come ci si aspetta.
//!
//! Fra l'ultimo controllo e il momento in cui un comando parte passano decine di millisecondi: dal terminale può essere
//! appena cominciato un altro conflitto sullo stesso file, e scriverci sopra lo farebbe sembrare risolto. Alcuni
//! comandi però prenotano lo stage appena partiti, e solo dopo leggono che cosa fare: da lì in poi nessun altro lo può
//! cambiare.

use std::path::PathBuf;

use talea_core::RepositoryLayout;
use tokio::sync::oneshot;

use super::Change;
use crate::error::GitError;
use crate::process::{Gate, MORE_THAN_A_PIPE};
use crate::runner::ChangingGit;
use crate::runner::answer::Answer;
use crate::runner::locks::{index_lock, wait_until_taken};
use crate::runner::protections::unpredictable_name;

/// Cambia delle voci dello stage come dice `decide`, che si chiede quando nessun altro le può più cambiare: ciò che
/// legge vale fino alla fine. Se fallisce, o se risponde che non c'è nulla da fare, lo stage resta com'è.
///
/// La richiesta ha la forma di `git update-index -z --index-info`. Se lo stage è di qualcun altro la risposta è
/// [`GitError::Busy`], ma `decide` può essere già stato chiesto. `id_length` è la lunghezza di un identificatore.
pub(crate) async fn change_entries(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    id_length: usize,
    decide: impl Future<Output = Result<Option<Vec<u8>>, GitError>>,
) -> Result<(), GitError> {
    let change = git.change(repository, "update-index", ["-z", "--index-info"]);
    let lock = index_lock(repository);
    let decide = async {
        // Git legge solo dopo aver provato a prenotarlo. Se non c'è riuscito non cambierà nulla in ogni caso, ma è meglio
        // accorgersene prima: la sua prenotazione resta vuota fino alla fine, quella di un commit fermo in un hook no.
        let found = lock.symlink_metadata();
        if !found.is_ok_and(|found| found.len() == 0) {
            let lock = lock.clone();
            return Err(GitError::Busy { lock });
        }
        decide.await
    };
    change.deciding(nothing_to_remove(id_length), decide).await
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

impl Change<'_> {
    /// Esegue il comando se `check` riesce, guardando quando lo stage è già prenotato. Vale per
    /// `git add --pathspec-from-file=-`, che senza file non fa nulla, ma non con `--all`: allora li prenderebbe tutti.
    ///
    /// Se in quest'istante lo stage lo sta usando qualcun altro, `check` può guardare prima che abbia finito. Dove
    /// conta c'è [`change_entries`].
    pub(crate) async fn run_if(
        self,
        check: impl Future<Output = Result<(), GitError>>,
    ) -> Result<(), GitError> {
        let (files, lock) = (self.input.clone(), index_lock(self.repository));
        let decide = async {
            wait_until_taken(&lock).await?;
            check.await?;
            Ok(Some(files))
        };
        self.deciding(Vec::new(), decide).await
    }

    /// Avvia il comando, gli consegna `preamble`, e poi ciò che risponde `decide`.
    async fn deciding(
        mut self,
        preamble: Vec<u8>,
        decide: impl Future<Output = Result<Option<Vec<u8>>, GitError>>,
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
        let outcome = match decided {
            Ok(Some(rest)) => {
                // Se intanto è finito, lo dice la sua risposta.
                let _ = answer.send(rest);
                return judge(running.await?, command, lock);
            }
            Ok(None) => Ok(()),
            Err(error) => Err(error),
        };
        // Per git il testo finisce qui. Senza dirglielo aspetterebbe per sempre, con lo stage prenotato.
        drop(answer);
        let _ = running.await;
        outcome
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
