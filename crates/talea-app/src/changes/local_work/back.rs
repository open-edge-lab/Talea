//! Una copia esatta che torna al suo posto, tutta o in parte.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, OperationError, RepositoryPath};
use talea_git::{
    Clearing, Purpose, SavedFiles, StagedFiles, Stamps, announce_again, as_staged, clear_files,
    is_work_file, known_contents, read_difference, read_head, unstage_files, wait_for_stage,
    written_from_any,
};

use super::LocalWork;
use crate::changes::ChangeTurn;
use crate::changes::attempt::TIME_TO_REPAIR;
use crate::changes::half_written::put_back_written;

impl LocalWork {
    /// Rimette tutto com'era. Se un file non si può riscrivere, gli altri tornano comunque. `seen` è da prima di aver
    /// controllato che si possano sostituire.
    pub async fn put_back(&self, turn: &ChangeTurn, seen: &Stamps) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let mut outcome = self.contents.restore(git, layout, seen).await;
        if let Some(stage) = &self.stage {
            outcome = outcome.and(stage.restore(git, layout).await);
            self.announce_again(turn).await;
        }
        Ok(outcome?)
    }

    /// Lo stage torna a conoscere il nome dei file nuovi che l'utente aveva annunciato.
    pub async fn announce_again(&self, turn: &ChangeTurn) {
        let (git, layout) = (turn.git(), turn.layout());
        let present = self.announced.iter();
        let present = present.filter(|path| is_work_file(layout, path)).cloned();
        if let Ok(present) = ChosenFiles::try_from(present.collect::<Vec<_>>())
            && let Err(error) = announce_again(git, layout, &present).await
        {
            // I file ci sono: per git sono solo nuovi.
            tracing::warn!(%error, "some files are no longer announced");
        }
    }

    /// Toglie ciò che un ritorno interrotto ha fatto in tempo a rimettere: lo stage, e i file che contengono proprio la
    /// copia. Gli altri li ha appena salvati l'utente, o sono ancora com'erano.
    pub async fn take_away(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let seen = Stamps::of(layout, self.files.iter());
        let returned = self.unchanged(turn).await?;
        unstage_files(git, layout, &self.files).await?;
        let Ok(returned) = ChosenFiles::try_from(returned) else {
            return Ok(());
        };
        let clearing = Clearing::WhatIsPossible;
        Ok(clear_files(git, layout, &returned, &seen, clearing).await?)
    }

    /// Come [`Self::put_back`], dopo che ha lavorato git. Un file con un contenuto che git non conosce lo ha salvato
    /// nel frattempo un altro programma, e resta com'è adesso.
    pub async fn put_back_over(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let seen = Stamps::of(layout, self.files.iter());
        let known = async {
            let (present, missing) = self.changed(turn).await?;
            let mut known = known_contents(git, layout, present).await?;
            known.extend(missing);
            Ok::<_, OperationError>(known)
        };
        let outcome = match known.await {
            Ok(known) => self.put_these_back(turn, &known, &seen).await,
            Err(error) => Err(error),
        };
        let newer = self.registered_since(turn).await?;
        self.put_stage_back(turn, &newer).await?;
        outcome
    }

    /// Rimedia a un comando che non è riuscito a riportare dei file alla versione in stage: riscrive quelli che
    /// mancano, e quelli che la contengono. Gli altri li ha salvati l'utente. Un file che intanto è finito in un commit
    /// resta come lì.
    ///
    /// Falso se uno non è tornato com'era: questa copia è l'unica di quello di prima. `is_touched` dice quali potevano
    /// essere stati tolti: gli altri restano come sono, anche se intanto l'utente li ha messi in stage o registrati.
    pub async fn undo_clearing(
        &self,
        turn: &ChangeTurn,
        is_touched: impl Fn(&RepositoryPath) -> bool,
    ) -> Result<bool, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let newer = self.registered_since(turn).await?;
        let is_newer = |path: &RepositoryPath| newer.contains(path.as_str());
        let written = async {
            let seen = Stamps::of(layout, self.files.iter());
            let (mut present, mut missing) = self.changed(turn).await?;
            present.retain(|path| is_touched(path) && !is_newer(path));
            missing.retain(|path| is_touched(path) && !is_newer(path));
            let mut cleared = as_staged(git.reader(), layout, present).await?;
            cleared.extend(missing);
            self.put_these_back(turn, &cleared, &seen).await
        };
        let written = written.await;
        self.put_stage_back(turn, &newer).await?;
        written?;
        let touched: Vec<_> = self.files.iter().filter(|path| is_touched(path)).collect();
        let registered = touched.iter().filter(|path| is_newer(path));
        let registered = registered.map(|path| (*path).clone()).collect();
        self.leave_as_registered(turn, registered).await?;
        let back = self.unchanged(turn).await?;
        Ok(touched.into_iter().all(|path| back.contains(path)))
    }

    /// File che un commit arrivato dopo la copia ha cambiato. Chi lo sta creando dal terminale tiene occupato lo stage
    /// finché non ha finito, e solo allora si sa che cosa contiene.
    async fn registered_since(
        &self,
        turn: &ChangeTurn,
    ) -> Result<BTreeSet<String>, OperationError> {
        let (git, layout) = (turn.git().reader(), turn.layout());
        if let Err(error) = wait_for_stage(layout, TIME_TO_REPAIR).await {
            tracing::warn!(%error, "another program is still using the stage");
        }
        let now = read_head(git, layout).await?.commit();
        match self.head.zip(now).filter(|(known, now)| known != now) {
            Some((known, now)) => Ok(read_difference(git, layout, known, now).await?),
            None => Ok(BTreeSet::new()),
        }
    }

    /// Dei file che Talea aveva già tolto, o riportato al commit di prima, e che ora sono in uno più nuovo: si vedono
    /// come lì, in stage e nella cartella. Se intanto l'utente ci ha scritto altro, resta quello.
    async fn leave_as_registered(
        &self,
        turn: &ChangeTurn,
        files: Vec<RepositoryPath>,
    ) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        // Quasi sempre.
        let Ok(files) = ChosenFiles::try_from(files) else {
            return Ok(());
        };
        unstage_files(git, layout, &files).await?;
        let staged = StagedFiles::read(git.reader(), layout, &files).await?;
        let files = files.iter().filter(|path| staged.contains(path));
        let before = self
            .head
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>();
        put_back_written(turn, files.cloned().collect(), &before).await
    }

    /// Rimette in stage ciò che c'era, tranne i file `newer`, che un commit arrivato intanto ha cambiato: la versione
    /// di prima sembrerebbe una modifica, e toglierebbe la sua. Lo stesso per uno che non aveva modifiche.
    async fn put_stage_back(
        &self,
        turn: &ChangeTurn,
        newer: &BTreeSet<String>,
    ) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let Some(stage) = &self.stage else {
            return Ok(());
        };
        let now = read_head(git.reader(), layout).await?.commit();
        match self.head {
            Some(known) if now != self.head => {
                let stage = stage.changed_since(git.reader(), layout, known).await?;
                stage.without(newer).restore(git, layout).await?;
            }
            _ => stage.restore(git, layout).await?,
        }
        self.announce_again(turn).await;
        Ok(())
    }

    /// File diversi dalla copia: quelli che ci sono, e quelli che mancano.
    async fn changed(
        &self,
        turn: &ChangeTurn,
    ) -> Result<(Vec<RepositoryPath>, Vec<RepositoryPath>), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let now = SavedFiles::read(git, layout, &self.files, Purpose::Recognise).await?;
        let changed = self.contents.changed_in(&now).into_iter();
        Ok(changed.partition(|path| is_work_file(layout, path)))
    }

    /// File che contengono proprio la copia.
    pub async fn unchanged(
        &self,
        turn: &ChangeTurn,
    ) -> Result<Vec<RepositoryPath>, OperationError> {
        let (present, missing) = self.changed(turn).await?;
        let files = self.files.iter();
        let same = files.filter(|path| !present.contains(path) && !missing.contains(path));
        Ok(same.cloned().collect())
    }

    /// Come [`Self::put_back`], ma solo questi file e senza lo stage.
    pub async fn put_these_back<'a>(
        &self,
        turn: &ChangeTurn,
        files: impl IntoIterator<Item = &'a RepositoryPath>,
        seen: &Stamps,
    ) -> Result<(), OperationError> {
        let contents = self.contents.only(files);
        Ok(contents.restore(turn.git(), turn.layout(), seen).await?)
    }

    /// Rimette i byte esatti dei file che si vogliono e che per git sono già tornati, cioè che contengono ciò che
    /// registra uno dei commit indicati. Uno che manca può avere preso un altro nome: resta così. Se non ci riesce il
    /// contenuto è comunque quello che git conosce.
    pub async fn put_exact_back(
        &self,
        turn: &ChangeTurn,
        versions: &[String],
        is_wanted: impl Fn(&RepositoryPath) -> bool,
    ) {
        // Spesso non se ne vuole nessuno.
        if !self.files.iter().any(&is_wanted) {
            return;
        }
        let put_back = async {
            let (git, layout) = (turn.git(), turn.layout());
            let seen = Stamps::of(layout, self.files.iter());
            let (mut present, _) = self.changed(turn).await?;
            present.retain(&is_wanted);
            // Uno stash ha un commit per i file nuovi solo se ce ne sono.
            let written = written_from_any(git, layout, versions, present).await?;
            self.put_these_back(turn, &written, &seen).await
        };
        if let Err(error) = put_back.await {
            tracing::warn!(%error, "some files came back as git knows them, not as they were");
        }
    }

    /// Rimette solo i file che non ci sono più.
    pub async fn put_missing_back(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (_, missing) = self.changed(turn).await?;
        // Uno che compare adesso lo ha scritto l'utente.
        let nothing = Stamps::of(turn.layout(), []);
        self.put_these_back(turn, &missing, &nothing).await
    }

    /// Come [`Self::put_back_over`], dopo un'operazione non riuscita: all'utente interessa perché non è
    /// riuscita, e un altro errore qui finisce solo nei log.
    pub async fn try_to_put_back(&self, turn: &ChangeTurn) {
        if let Err(error) = self.put_back_over(turn).await {
            tracing::error!(%error, "the local changes could not be put back");
        }
    }
}
