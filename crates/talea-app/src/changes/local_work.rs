//! Modifiche locali com'erano prima di un'operazione, per poterle rimettere a posto.

use std::collections::BTreeSet;

use talea_core::{
    ChangeKind, ChosenFiles, ErrorCode, FileChange, OperationError, RepositoryPath, WorkTreeStatus,
};
use talea_git::{
    GitError, Purpose, SavedFiles, StagedFiles, Stamps, is_work_file, read_head, written_from,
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
        let (contents, stage) = tokio::try_join!(contents, stage)?;
        Ok(Self {
            files,
            contents,
            stage,
            stamps,
        })
    }

    pub fn files(&self) -> &ChosenFiles {
        &self.files
    }

    pub fn stage(&self) -> Option<&StagedFiles> {
        self.stage.as_ref()
    }

    /// Per accorgersi se un altro programma salva un file dopo che è stato copiato.
    pub fn stamps(&self) -> &Stamps {
        &self.stamps
    }

    /// Vero se ogni file è come in uno dei due momenti: per esempio dopo un ritorno indietro che si è
    /// fermato a metà, e che si può ripetere.
    pub fn is_between(&self, one: &Self, other: &Self) -> bool {
        let is_same_stage = match (&self.stage, &one.stage, &other.stage) {
            (Some(stage), Some(one), Some(other)) => stage.is_between(one, other),
            _ => true,
        };
        is_same_stage && self.contents.is_between(&one.contents, &other.contents)
    }

    /// Rimette tutto com'era. Se un file non si può riscrivere, gli altri tornano comunque.
    pub async fn put_back(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let mut outcome = self.contents.restore(git, layout).await;
        if let Some(stage) = &self.stage {
            outcome = outcome.and(stage.restore(git, layout).await);
        }
        Ok(outcome?)
    }

    /// Come [`Self::put_back`], dopo che i file sono stati tolti dalla cartella, anche solo in parte. Uno
    /// salvato nel frattempo da un altro programma resta com'è adesso.
    pub async fn put_back_cleared(&self, turn: &ChangeTurn) -> Result<(), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let head = read_head(git.reader(), layout).await?.commit();
        let head: Vec<_> = head.iter().map(ToString::to_string).collect();
        // Quelli che mancano li ha tolti il comando.
        let mut outcome = match self.changed_by_git(turn, &head).await {
            Ok((written, missing)) => {
                self.put_these_back(turn, written.iter().chain(&missing))
                    .await
            }
            Err(error) => Err(error),
        };
        if let Some(stage) = &self.stage {
            outcome = outcome.and(Ok(stage.restore(git, layout).await?));
        }
        outcome
    }

    /// Fra i file diversi dalla copia, quelli che per git contengono ciò che registra uno dei commit indicati, e che
    /// può quindi aver scritto solo un comando; poi quelli che mancano.
    async fn changed_by_git(
        &self,
        turn: &ChangeTurn,
        versions: &[String],
    ) -> Result<(Vec<RepositoryPath>, Vec<RepositoryPath>), OperationError> {
        let (git, layout) = (turn.git(), turn.layout());
        let now = SavedFiles::read(git, layout, &self.files, Purpose::Recognise).await?;
        let changed = self.contents.changed_in(&now).into_iter();
        let (mut present, missing): (Vec<_>, Vec<_>) =
            changed.partition(|path| is_work_file(layout, path));
        let mut written = Vec::new();
        for commit in versions {
            // Uno stash ha un commit per i file nuovi solo se ce ne sono: se manca, non se ne sa nulla.
            let known = written_from(git, layout, commit, present.clone()).await;
            let known = known.unwrap_or_default();
            present.retain(|path| !known.contains(path));
            written.extend(known);
        }
        Ok((written, missing))
    }

    async fn put_these_back<'a>(
        &self,
        turn: &ChangeTurn,
        files: impl IntoIterator<Item = &'a RepositoryPath>,
    ) -> Result<(), OperationError> {
        let contents = self.contents.only(files);
        Ok(contents.restore(turn.git(), turn.layout()).await?)
    }

    /// Rimette solo i file scelti da `is_wanted`.
    pub async fn put_back_only(
        &self,
        turn: &ChangeTurn,
        is_wanted: impl Fn(&str) -> bool,
    ) -> Result<(), OperationError> {
        let wanted = self.files.iter().filter(|path| is_wanted(path.as_str()));
        self.put_these_back(turn, wanted).await
    }

    /// Rimette i byte esatti dei file che per git sono già tornati, cioè che contengono ciò che registra uno
    /// dei commit indicati. Uno che manca può avere preso un altro nome: resta così. Se non ci riesce il contenuto è
    /// comunque quello che git conosce.
    pub async fn put_exact_back(&self, turn: &ChangeTurn, versions: &[String]) {
        let put_back = async {
            let (written, _) = self.changed_by_git(turn, versions).await?;
            self.put_these_back(turn, &written).await
        };
        if let Err(error) = put_back.await {
            tracing::warn!(%error, "some files came back as git knows them, not as they were");
        }
    }

    /// Come [`Self::put_back`], dopo un'operazione non riuscita: all'utente interessa perché non è
    /// riuscita, e un altro errore qui finisce solo nei log.
    pub async fn try_to_put_back(&self, turn: &ChangeTurn) {
        if let Err(error) = self.put_back(turn).await {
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
fn announced_files(unstaged: &[FileChange]) -> BTreeSet<&str> {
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
