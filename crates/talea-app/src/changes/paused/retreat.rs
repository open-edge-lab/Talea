//! Il ritorno indietro da un'operazione in pausa, o dal commit su cui si è fermata.
//!
//! Git riscrive ciò che trova, anche un file salvato un attimo prima. Qui i file dell'operazione li toglie Talea, dopo
//! aver guardato che cosa contengono, e a git resta poco da fare. Se non ci si riesce, per esempio perché un altro
//! programma ne tiene aperto uno, tornano com'erano.

use std::collections::BTreeSet;

use talea_core::{
    ChosenFiles, CommitId, ErrorCode, Head, OperationError, PausedOperation, WorkTreeStatus,
};
use talea_git::{
    Rewrite, StagedFiles, Stamps, Step, begin_abandoning, end_abandoning, forget_leftovers,
    forget_paused, is_half_abandoned, leave_rebase, read_head, read_status, remove_files,
    restore_from_stage, resume, take_back, written_from,
};
use tokio_util::sync::CancellationToken;

use super::own_changes::{changed_twice, only_staged};
use super::suspended::{Suspended, without_submodules};
use super::way::{Way, is_with_patches};
use crate::changes::ChangeTurn;
use crate::changes::half_written::put_back_written;
use crate::changes::local_work::{ChangedFiles, LocalWork, Scope, choose, parse_all};

/// Ciò che serve per tornare indietro, e per rimettere tutto com'era se non ci si riesce.
pub struct Retreat {
    /// Dove ci si trova.
    head: Head,
    /// Commit a cui si torna. Manca se git non lo ricorda, o se non ce n'erano.
    target: Option<CommitId>,
    /// File già diversi dallo stage un attimo prima: non li ha scritti git.
    known: BTreeSet<String>,
    /// File dell'operazione, in stage o in conflitto, e com'erano lì.
    brought: Option<ChosenFiles>,
    stage: StagedFiles,
    /// Fra quelli, i file risolti e poi cambiati ancora.
    edited: Option<ChosenFiles>,
    /// Copia di quelli, e dei file in conflitto con i segni o con ciò che l'utente ha già scritto: il loro contenuto
    /// non è altrove.
    choices: Option<LocalWork>,
    /// Quando erano stati scritti, prima di guardare che cosa contengono.
    seen: Stamps,
    /// Un tentativo di prima si è interrotto dopo aver già tolto qualcosa.
    was_half_abandoned: bool,
}

impl Retreat {
    /// `own` sono altri file dell'utente, che chi chiama può aver appena tolto dallo stage, e `recreated` quelli che ha
    /// riscritto dopo che l'operazione li aveva eliminati: restano come sono. Se dopo `suspended` ha salvato o messo in
    /// stage qualcosa fra quelli dell'operazione, è meglio che la guardi di nuovo.
    pub async fn prepare(
        turn: &ChangeTurn,
        suspended: &Suspended,
        target: Option<CommitId>,
        own: impl Iterator<Item = &str>,
        recreated: &[String],
        seen: Stamps,
    ) -> Result<Self, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let ready = read_status(git.reader(), layout).await?;
        let ready = without_submodules(turn, ready);
        refuse_newer(&suspended.status, &ready)?;
        let own: BTreeSet<_> = own.map(str::to_owned).collect();
        let of_operation = only_staged(&ready);
        let brought = ChangedFiles::of(&of_operation).tracked.into_iter();
        let brought = brought
            .filter(|name| !own.contains(*name) && !recreated.iter().any(|known| known == name));
        let brought = choose(brought)?;
        let stage = match &brought {
            Some(files) => StagedFiles::read(git.reader(), layout, files).await?,
            None => StagedFiles::default(),
        };
        let edited = &changed_twice(&ready) - &own;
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
        let mut known = own;
        known.extend(ready.unstaged.into_iter().map(|file| file.path));
        known.extend(ready.untracked);
        Ok(Self {
            head: ready.head,
            target,
            known,
            brought,
            stage,
            edited,
            choices,
            seen,
            was_half_abandoned: is_half_abandoned(layout, &suspended.paused),
        })
    }

    /// Abbandona l'operazione.
    pub async fn abandon(
        &self,
        turn: &ChangeTurn,
        suspended: &Suspended,
        way: Way,
    ) -> Result<Rewrite, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let abort = async |step: Step| {
            let never = CancellationToken::new();
            let outcome = resume(git, layout, &suspended.paused, step, &never).await;
            outcome.map_err(OperationError::from)
        };
        if let Way::Alone(step) = way {
            // Si rinuncia anche alle modifiche di un file già risolto: git si fermerebbe lì davanti.
            if let Some(edited) = &self.edited {
                restore_from_stage(git, layout, edited).await?;
            }
            return abort(step).await;
        }
        begin_abandoning(layout, &suspended.paused)?;
        self.take_away(turn).await?;
        let left = match way {
            Way::Leave(start) => {
                let left = leave_rebase(git, layout, &start).await?;
                let is_there = is_same_place(&read_head(git.reader(), layout).await?, &start);
                if left != Rewrite::Done && !is_there {
                    return Ok(left);
                }
                left
            }
            Way::Forget => Rewrite::Done,
            Way::Abort | Way::Alone(_) => return abort(Step::Abort).await,
        };
        forget_paused(git, layout, &suspended.paused).await?;
        forget_leftovers(git, layout).await?;
        Ok(left)
    }

    /// Al branch git ci è arrivato, ma si è lamentato: un file aperto in un altro programma è rimasto com'era nel
    /// rebase, e sembrerebbe una modifica dell'utente. Restituisce i nomi di quelli che non si riesce a rimettere.
    pub async fn replace_left_behind(&self, turn: &ChangeTurn) -> Vec<String> {
        let Err(error) = self.replace_written(turn, self.head.commit()).await else {
            return Vec::new();
        };
        tracing::warn!(%error, "some files are still as the abandoned rebase left them");
        let now = match read_status(turn.git().reader(), turn.layout()).await {
            Ok(now) => without_submodules(turn, now),
            Err(error) => {
                tracing::warn!(%error, "their names are unknown");
                return Vec::new();
            }
        };
        let changed = now.unstaged.into_iter().map(|file| file.path);
        let names = changed.chain(now.untracked);
        names.filter(|name| !self.known.contains(name)).collect()
    }

    /// Lascia perdere il commit su cui l'operazione si è fermata, e passa al successivo.
    pub async fn skip(
        &self,
        turn: &ChangeTurn,
        paused: &PausedOperation,
        interruption: &CancellationToken,
    ) -> Result<Rewrite, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let is_alone = is_with_patches(layout, paused) || self.head.commit().is_none();
        let step = match paused {
            PausedOperation::Rebase { .. } if !is_alone => Step::Next,
            _ => Step::Skip,
        };
        if !is_alone {
            self.take_away(turn).await?;
        }
        Ok(resume(git, layout, paused, step, interruption).await?)
    }

    /// Toglie i file dell'operazione. Se uno è stato salvato dopo che lo si è guardato restano tutti dove sono.
    async fn take_away(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        if let Some(files) = &self.brought {
            take_back(git, layout, files, &self.seen).await?;
        }
        if read_head(git.reader(), layout).await? == self.head {
            return Ok(());
        }
        let detail = "a commit was created in the meantime, and would be left behind";
        Err(OperationError::new(ErrorCode::FilesChanged, detail))
    }

    /// Non è riuscito, e l'operazione è ancora lì: rimette i file com'erano, tranne quelli che intanto ha salvato
    /// l'utente. A lui interessa perché non è riuscito: ciò che non va qui finisce nei log.
    pub async fn make_up(&self, turn: &ChangeTurn) {
        match self.replace_half_written(turn).await {
            // Se era già a metà da prima, ciò che mancava manca ancora.
            Ok(()) if !self.was_half_abandoned => end_abandoning(turn.layout()),
            Ok(()) => {}
            Err(error) => {
                tracing::error!(%error, "a failed step back was not repaired completely");
            }
        }
        if let Some(choices) = &self.choices {
            choices.try_to_put_back(turn).await;
        }
    }

    /// Ciò che l'operazione aveva portato, e che si è già tolto o riscritto: concludendola mancherebbe.
    async fn replace_half_written(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let mut stage = self.stage.restore(git, layout).await;
        if stage.is_err() && self.is_stage_right(turn).await? {
            // Lo sta usando qualcun altro, ma non era ancora cambiato.
            stage = Ok(());
        }
        // Anche se non è quello giusto: da lì tornano comunque i file che contiene.
        self.replace_written(turn, self.target).await?;
        Ok(stage?)
    }

    async fn is_stage_right(&self, turn: &ChangeTurn) -> Result<bool, OperationError> {
        let Some(files) = &self.brought else {
            return Ok(true);
        };
        let now = StagedFiles::read(turn.git().reader(), turn.layout(), files).await?;
        Ok(now == self.stage)
    }

    /// Rimette com'erano i file che ha scritto git, e che lo stage non contiene così. `source` è il commit da cui
    /// possono venire quelli nuovi.
    async fn replace_written(
        &self,
        turn: &ChangeTurn,
        source: Option<CommitId>,
    ) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let now = without_submodules(turn, read_status(git.reader(), layout).await?);
        let is_unknown = |name: &&str| !self.known.contains(*name);
        if let Some(source) = source {
            // Prima quelli che l'operazione aveva tolto, e che ci sono di nuovo: possono essere al posto di una
            // cartella. Una cartella nuova invece è un altro repository.
            let new = now.untracked.iter().map(String::as_str);
            let new = parse_all(new.filter(|name| !name.ends_with('/')).filter(is_unknown))?;
            let seen = Stamps::of(layout, &new);
            let written = written_from(git, layout, &source.to_string(), new).await?;
            remove_files(layout, &written, &seen)?;
        }
        let changed = now.unstaged.iter().map(|file| file.path.as_str());
        let changed = parse_all(changed.filter(is_unknown))?;
        let versions = [self.head.commit(), self.target].into_iter().flatten();
        let versions: Vec<_> = versions.map(|commit| commit.to_string()).collect();
        put_back_written(turn, changed, &versions).await
    }
}

/// Lo stesso branch, anche se intanto è andato avanti, o lo stesso commit senza branch.
fn is_same_place(one: &Head, other: &Head) -> bool {
    match (one, other) {
        (Head::Branch { name, .. }, Head::Branch { name: other, .. }) => name == other,
        _ => one == other,
    }
}

/// Fra i file dell'operazione non deve esserci nulla di nuovo: non si saprebbe che è dell'utente.
fn refuse_newer(before: &WorkTreeStatus, ready: &WorkTreeStatus) -> Result<(), OperationError> {
    let (known, now) = (only_staged(before), only_staged(ready));
    let (known, now) = (ChangedFiles::of(&known), ChangedFiles::of(&now));
    let is_same_stage = now.tracked.is_subset(&known.tracked);
    if is_same_stage && changed_twice(ready).is_subset(&changed_twice(before)) {
        return Ok(());
    }
    let detail = "a file of the paused operation was saved in the meantime";
    Err(OperationError::new(ErrorCode::FilesChanged, detail))
}
