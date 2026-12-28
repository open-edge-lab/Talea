//! Il ritorno indietro da un'operazione in pausa, o dal commit su cui si è fermata. Git può non riuscirci, per esempio
//! perché un altro programma tiene aperto un file, e allora si ferma dopo averne già riscritti altri.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, Head, OperationError};
use talea_git::{
    Rewrite, Stamps, Step, read_status, remove_files, restore_from_stage, resume, written_from,
};
use tokio_util::sync::CancellationToken;

use super::own_changes::changed_twice;
use super::suspended::{Suspended, without_submodules};
use crate::changes::ChangeTurn;
use crate::changes::half_written::put_back_written;
use crate::changes::local_work::{LocalWork, Scope, choose, parse_all};

/// Ciò che serve per rimettere tutto com'era, se il ritorno non riesce.
pub struct Retreat {
    /// Commit in cui ci si trova.
    head: Option<CommitId>,
    /// Commit a cui si torna. Manca se git non lo ricorda, o se non ce n'erano.
    target: Option<CommitId>,
    /// File già diversi dallo stage un attimo prima: non li ha scritti git.
    known: BTreeSet<String>,
    /// File risolti, e poi cambiati ancora.
    edited: Option<ChosenFiles>,
    /// Copia di quelli, e dei file in conflitto con i segni o con ciò che l'utente ha già scritto: git li riscrive, e
    /// il loro contenuto non è altrove.
    choices: Option<LocalWork>,
}

impl Retreat {
    /// `own` sono altri file dell'utente, che ha appena tolto dallo stage chi chiama.
    pub async fn prepare(
        turn: &ChangeTurn,
        target: Option<CommitId>,
        own: impl Iterator<Item = &str>,
    ) -> Result<Self, OperationError> {
        let ready = read_status(turn.git().reader(), turn.layout()).await?;
        let ready = without_submodules(turn, ready);
        let mut known: BTreeSet<_> = own.map(str::to_owned).collect();
        known.extend(ready.unstaged.iter().map(|file| file.path.clone()));
        known.extend(ready.untracked.iter().cloned());
        let edited = changed_twice(&ready);
        let edited = choose(edited.iter().map(String::as_str))?;
        let conflicted = ready.conflicted.iter().map(|file| file.path.as_str());
        let choices = conflicted.chain(edited.iter().flat_map(ChosenFiles::names));
        let choices = match choose(choices)? {
            Some(files) => {
                // Anche lo stage: abbandonando delle patch git lo riscrive prima dei file.
                let scope = Scope::FilesAndStage(&ready);
                Some(LocalWork::keep(turn, files, scope).await?)
            }
            None => None,
        };
        Ok(Self {
            head: ready.head.commit(),
            target,
            known,
            edited,
            choices,
        })
    }

    /// Abbandona l'operazione. Si rinuncia anche alle modifiche di un file già risolto: git si fermerebbe lì davanti.
    pub async fn abandon(
        &self,
        turn: &ChangeTurn,
        suspended: &Suspended,
    ) -> Result<Rewrite, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        if let Some(edited) = &self.edited {
            restore_from_stage(git, layout, edited).await?;
        }
        let step = match suspended.status.head {
            // Git non sa tornare a un branch senza commit. Saltare l'unico in corso ha lo stesso effetto.
            Head::Unborn { .. } => Step::Skip,
            _ => Step::Abort,
        };
        let never = CancellationToken::new();
        Ok(resume(git, layout, &suspended.paused, step, &never).await?)
    }

    /// Non è riuscito, e l'operazione è ancora lì: rimette i file com'erano, tranne quelli che intanto ha salvato
    /// l'utente. A lui interessa perché non è riuscito: ciò che non va qui finisce nei log.
    pub async fn make_up<E>(&self, turn: &ChangeTurn, outcome: &Result<Rewrite, E>) {
        // Se git ha detto quali file glielo impedivano, non ha ancora toccato nulla.
        if outcome.is_err()
            && let Err(error) = self.replace_half_written(turn).await
        {
            tracing::error!(%error, "a failed step back was not repaired completely");
        }
        if let Some(choices) = &self.choices {
            choices.try_to_put_back(turn).await;
        }
    }

    /// Ciò che l'operazione aveva portato, e che git può aver già tolto o riscritto: concludendola mancherebbe.
    async fn replace_half_written(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let now = without_submodules(turn, read_status(git.reader(), layout).await?);
        let is_unknown = |name: &&str| !self.known.contains(*name);
        if let Some(target) = self.target {
            // Prima quelli che l'operazione aveva tolto, e che git ha già rimesso: possono essere al posto di una
            // cartella. Una cartella nuova invece è un altro repository.
            let new = now.untracked.iter().map(String::as_str);
            let new = parse_all(new.filter(|name| !name.ends_with('/')).filter(is_unknown))?;
            let seen = Stamps::of(layout, &new);
            let written = written_from(git, layout, &target.to_string(), new).await?;
            remove_files(layout, &written, &seen)?;
        }
        let changed = now.unstaged.iter().map(|file| file.path.as_str());
        let changed = parse_all(changed.filter(is_unknown))?;
        let versions = [self.head, self.target].into_iter().flatten();
        let versions: Vec<_> = versions.map(|commit| commit.to_string()).collect();
        put_back_written(turn, changed, &versions).await
    }
}
