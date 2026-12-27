//! Modifiche locali com'erano prima di un'operazione, per poterle rimettere a posto.

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{
    Clearing, GitError, Purpose, SavedFiles, StagedFiles, Stamps, announce_again, as_staged,
    clear_files, is_work_file, known_contents, read_head, unstage_files, written_from,
};

use super::ChangeTurn;
pub use super::changed_files::{ChangedFiles, announced_files, choose, parse_all};

/// Copia esatta di alcuni file di lavoro e, se serve, di ciò che lo stage ne contiene.
#[derive(Debug, Clone)]
pub struct LocalWork {
    files: ChosenFiles,
    contents: SavedFiles,
    /// Manca se l'operazione non lo tocca.
    stage: Option<StagedFiles>,
    /// Quelli di cui lo stage conosceva solo il nome (`git add -N`). Uno stash non lo può ricordare.
    announced: Vec<RepositoryPath>,
    /// Quando sono stati scritti i file copiati.
    stamps: Stamps,
    /// Ultimo commit in quel momento.
    head: Option<CommitId>,
}

/// Che cosa cambierà l'operazione.
#[derive(Debug, Clone, Copy)]
pub enum Scope<'a> {
    Files,
    /// Lo stato dice di quali file lo stage conosce solo il nome.
    FilesAndStage(&'a WorkTreeStatus),
}

impl LocalWork {
    /// Copia dei file come sono adesso.
    pub async fn keep(
        turn: &ChangeTurn,
        files: ChosenFiles,
        scope: Scope<'_>,
    ) -> Result<Self, OperationError> {
        let mut work = Self::read(turn, files, Purpose::Keep, scope.has_stage()).await?;
        if let Scope::FilesAndStage(status) = scope {
            let announced = announced_files(&status.unstaged);
            work.stage = work.stage.map(|stage| stage.forgetting(&announced));
            let files = work.files.iter();
            let files = files.filter(|path| announced.contains(path.as_str()));
            work.announced = files.cloned().collect();
        }
        Ok(work)
    }

    /// File e stage come sono adesso, solo per poterli confrontare.
    pub async fn look(turn: &ChangeTurn, files: ChosenFiles) -> Result<Self, OperationError> {
        Self::read(turn, files, Purpose::Recognise, true).await
    }

    /// Come sono adesso gli stessi file, solo per poterli confrontare.
    pub async fn now(&self, turn: &ChangeTurn) -> Result<Self, OperationError> {
        let files = self.files.clone();
        Self::read(turn, files, Purpose::Recognise, self.stage.is_some()).await
    }

    async fn read(
        turn: &ChangeTurn,
        files: ChosenFiles,
        purpose: Purpose,
        has_stage: bool,
    ) -> Result<Self, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let stamps = Stamps::of(layout, files.iter());
        let stage = async {
            Ok::<_, GitError>(if has_stage {
                Some(StagedFiles::read(git.reader(), layout, &files).await?)
            } else {
                None
            })
        };
        let contents = SavedFiles::read(git, layout, &files, purpose);
        let head = read_head(git.reader(), layout);
        let (contents, stage, head) = tokio::try_join!(contents, stage, head)?;
        Ok(Self {
            files,
            contents,
            stage,
            announced: Vec::new(),
            stamps,
            head: head.commit(),
        })
    }

    pub fn files(&self) -> &ChosenFiles {
        &self.files
    }

    pub fn stage(&self) -> Option<&StagedFiles> {
        self.stage.as_ref()
    }

    /// Commit a cui appartengono le modifiche: con un altro sotto, la copia esatta può non andare bene.
    pub fn head(&self) -> Option<CommitId> {
        self.head
    }

    /// Per accorgersi se un altro programma salva un file dopo che è stato copiato.
    pub fn stamps(&self) -> &Stamps {
        &self.stamps
    }

    /// File che non sono come in nessuno dei due momenti: per esempio, dopo un ritorno indietro che si è fermato a
    /// metà, quelli che ha cambiato qualcun altro.
    pub fn unlike(&self, one: &Self, other: &Self) -> BTreeSet<RepositoryPath> {
        let contents = self.contents.unlike(&one.contents, &other.contents);
        let staged = match (&self.stage, &one.stage, &other.stage) {
            (Some(stage), Some(one), Some(other)) => stage.unlike(one, other),
            _ => Vec::new(),
        };
        contents.into_iter().chain(staged).collect()
    }

    /// Dimentica com'erano gli altri file.
    pub fn remember_only(&mut self, is_wanted: impl Fn(&RepositoryPath) -> bool) {
        let wanted: Vec<_> = self.files.iter().filter(|path| is_wanted(path)).collect();
        self.contents = self.contents.only(wanted.iter().copied());
        self.stage = self.stage.take().map(|stage| stage.only(wanted));
    }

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

    /// Toglie ciò che un ritorno interrotto ha fatto in tempo a rimettere: lo stage, e i file che contengono proprio la copia.
    /// Gli altri li ha appena salvati l'utente, o sono ancora com'erano.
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
        self.put_stage_back(turn).await?;
        outcome
    }

    /// Rimedia a un comando che non è riuscito a riportare dei file alla versione in stage: riscrive quelli che mancano, e
    /// quelli che la contengono. Gli altri li ha salvati l'utente.
    ///
    /// Falso se ne ha salvato uno che non c'era più: resta il suo, e questa copia è l'unica di quello di prima. `is_touched`
    /// dice quali potevano essere stati tolti: gli altri restano come sono, anche se intanto l'utente li ha messi in stage o
    /// registrati.
    pub async fn undo_clearing(
        &self,
        turn: &ChangeTurn,
        is_touched: impl Fn(&RepositoryPath) -> bool,
    ) -> Result<bool, OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let written = async {
            let seen = Stamps::of(layout, self.files.iter());
            let (mut present, mut missing) = self.changed(turn).await?;
            present.retain(&is_touched);
            missing.retain(&is_touched);
            let mut cleared = as_staged(git.reader(), layout, present.clone()).await?;
            let is_whole = cleared.len() == present.len();
            cleared.extend(missing);
            self.put_these_back(turn, &cleared, &seen).await?;
            Ok(is_whole)
        };
        let written = written.await;
        self.put_stage_back(turn).await?;
        written
    }

    /// Rimette in stage ciò che c'era. Se intanto qualcuno ha creato un commit, un file che non aveva modifiche deve restare
    /// com'è lì: la versione di prima sembrerebbe una modifica, e toglierebbe la sua.
    async fn put_stage_back(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let Some(stage) = &self.stage else {
            return Ok(());
        };
        let now = read_head(git.reader(), layout).await?.commit();
        match self.head {
            Some(known) if now != self.head => {
                let stage = stage.changed_since(git.reader(), layout, known).await?;
                stage.restore(git, layout).await?;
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

    /// Rimette i byte esatti dei file che per git sono già tornati, cioè che contengono ciò che registra uno
    /// dei commit indicati. Uno che manca può avere preso un altro nome: resta così. Se non ci riesce il contenuto è
    /// comunque quello che git conosce.
    pub async fn put_exact_back(&self, turn: &ChangeTurn, versions: &[String]) {
        let put_back = async {
            let seen = Stamps::of(turn.layout(), self.files.iter());
            let (mut present, _) = self.changed(turn).await?;
            let mut written = Vec::new();
            for commit in versions {
                // Uno stash ha un commit per i file nuovi solo se ce ne sono: se manca, non se ne sa nulla.
                let known = written_from(turn.git(), turn.layout(), commit, present.clone()).await;
                let known = known.unwrap_or_default();
                present.retain(|path| !known.contains(path));
                written.extend(known);
            }
            self.put_these_back(turn, &written, &seen).await
        };
        if let Err(error) = put_back.await {
            tracing::warn!(%error, "some files came back as git knows them, not as they were");
        }
    }

    /// Come [`Self::put_back_over`], dopo un'operazione non riuscita: all'utente interessa perché non è
    /// riuscita, e un altro errore qui finisce solo nei log.
    pub async fn try_to_put_back(&self, turn: &ChangeTurn) {
        if let Err(error) = self.put_back_over(turn).await {
            tracing::error!(%error, "the local changes could not be put back");
        }
    }
}

impl Scope<'_> {
    fn has_stage(self) -> bool {
        matches!(self, Self::FilesAndStage(_))
    }
}
