//! Modifiche locali com'erano prima di un'operazione, per poterle rimettere a posto.

mod back;

use std::collections::BTreeSet;

use talea_core::{ChosenFiles, CommitId, OperationError, RepositoryPath, WorkTreeStatus};
use talea_git::{GitError, NewFile, Purpose, SavedFiles, StagedFiles, Stamps, read_head};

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

    /// Che cosa contenevano alcuni dei file.
    pub fn contents_of(&self, files: &[RepositoryPath]) -> SavedFiles {
        self.contents.only(files)
    }

    /// Un file com'era, pronto a tornare al suo posto.
    pub async fn new_file(
        &self,
        turn: &ChangeTurn,
        path: &RepositoryPath,
    ) -> Result<NewFile, GitError> {
        self.contents
            .new_file(turn.git(), turn.layout(), path)
            .await
    }

    /// Per i file che ci sono anche in una copia più recente, ricorda quella.
    pub fn update(&mut self, newer: Self) {
        self.contents.update(newer.contents);
        if let (Some(stage), Some(newer)) = (&mut self.stage, newer.stage) {
            stage.update(newer);
        }
    }

    /// Dimentica com'erano gli altri file.
    pub fn remember_only(&mut self, is_wanted: impl Fn(&RepositoryPath) -> bool) {
        let wanted: Vec<_> = self.files.iter().filter(|path| is_wanted(path)).collect();
        self.contents = self.contents.only(wanted.iter().copied());
        self.stage = self.stage.take().map(|stage| stage.only(wanted));
    }
}

impl Scope<'_> {
    fn has_stage(self) -> bool {
        matches!(self, Self::FilesAndStage(_))
    }
}
