//! Modifiche locali com'erano prima di un'operazione, per poterle rimettere a posto.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ChosenFiles, CommitId, ErrorCode, FileChange, OperationError, RepositoryPath,
    WorkTreeStatus,
};
use talea_git::{
    GitError, Purpose, SavedFiles, StagedFiles, Stamps, is_work_file, known_contents, read_head,
    written_from,
};

use super::ChangeTurn;

/// Copia esatta di alcuni file di lavoro e, se serve, di ciò che lo stage ne contiene.
#[derive(Debug, Clone)]
pub struct LocalWork {
    files: ChosenFiles,
    contents: SavedFiles,
    /// Manca se l'operazione non lo tocca.
    stage: Option<StagedFiles>,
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
        }
        Ok(outcome?)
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
        let mut outcome = match known.await {
            Ok(known) => self.put_these_back(turn, &known, &seen).await,
            Err(error) => Err(error),
        };
        if let Some(stage) = &self.stage {
            outcome = outcome.and(Ok(stage.restore(git, layout).await?));
        }
        outcome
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

/// File di cui lo stage conosce solo il nome (`git add -N`).
pub fn announced_files(unstaged: &[FileChange]) -> BTreeSet<&str> {
    let announced = unstaged.iter().filter(|file| {
        matches!(
            file.change,
            ChangeKind::Added | ChangeKind::Renamed { .. } | ChangeKind::Copied { .. }
        )
    });
    announced.map(|file| file.path.as_str()).collect()
}

/// Nomi dei file con modifiche locali, divisi fra quelli che git conosce e quelli nuovi. Un file
/// rinominato ne ha due.
#[derive(Debug, Default)]
pub struct ChangedFiles<'a> {
    pub tracked: BTreeSet<&'a str>,
    pub new: BTreeSet<&'a str>,
}

impl<'a> ChangedFiles<'a> {
    pub fn of(status: &'a WorkTreeStatus) -> Self {
        let changes = status.staged.iter().chain(&status.unstaged);
        let names = changes.flat_map(|file| {
            let previous = match &file.change {
                ChangeKind::Renamed { from } => Some(from.as_str()),
                _ => None,
            };
            previous.into_iter().chain([file.path.as_str()])
        });
        let conflicted = status.conflicted.iter().map(|file| file.path.as_str());
        let tracked: BTreeSet<_> = names.chain(conflicted).collect();
        let new = status.untracked.iter().map(String::as_str);
        // Una cartella è un altro repository. Un file tolto dallo stage e ancora sul disco compare anche
        // fra i nuovi.
        let new = new.filter(|name| !name.ends_with('/') && !tracked.contains(name));
        Self {
            new: new.collect(),
            tracked,
        }
    }

    pub fn all(&self) -> BTreeSet<&'a str> {
        &self.tracked | &self.new
    }
}

/// Niente se non ci sono nomi.
pub fn choose<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Result<Option<ChosenFiles>, OperationError> {
    Ok(ChosenFiles::try_from(parse_all(names)?).ok())
}

/// I nomi arrivano da git: uno che porta fuori dal repository non è un file da toccare.
pub fn parse_all<'a>(
    names: impl IntoIterator<Item = &'a str>,
) -> Result<Vec<RepositoryPath>, OperationError> {
    let names = names.into_iter();
    names
        .map(|name| {
            RepositoryPath::parse(name).ok_or_else(|| {
                let detail = format!("{name:?} is not a file of the repository");
                OperationError::new(ErrorCode::FilesChanged, detail)
            })
        })
        .collect()
}
