//! A che punto è un file in conflitto, e l'operazione che ce lo ha messo.

use std::time::Instant;

use talea_core::{Head, PausedOperation, RepositoryLayout, RepositoryPath};

use crate::conflicts::has_conflicts;
use crate::discard::copy_stage;
use crate::error::GitError;
use crate::head::read_head;
use crate::paused::read_paused;
use crate::runner::{ChangingGit, Git, PATIENCE, Reach, Reservation, change_entries};
use crate::stage::stage_file_in;
use crate::staged_file::{StagedFile, refresh_if_possible};

/// Ciò da cui dipende che cosa si può fare di un file in conflitto. Se intanto qualcosa cambia, per esempio perché dal
/// terminale si va avanti, ciò che si stava per fare non vale più.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictState {
    staged: StagedFile,
    paused: Option<PausedOperation>,
    head: Head,
}

/// Che cosa si vuole nello stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Staging {
    /// Proprio queste voci.
    Entries(StagedFile),
    /// Il file com'è nella cartella.
    AsItIs,
}

impl ConflictState {
    pub async fn read(
        git: &Git,
        repository: &RepositoryLayout,
        path: &RepositoryPath,
    ) -> Result<Self, GitError> {
        let (staged, paused, head) = tokio::try_join!(
            StagedFile::read(git, repository, path),
            read_paused(git, repository),
            read_head(git, repository),
        )?;
        Ok(Self {
            staged,
            paused,
            head,
        })
    }

    pub fn path(&self) -> &RepositoryPath {
        self.staged.path()
    }

    pub fn staged(&self) -> &StagedFile {
        &self.staged
    }

    pub fn paused(&self) -> Option<&PausedOperation> {
        self.paused.as_ref()
    }

    pub fn head(&self) -> &Head {
        &self.head
    }

    /// Lo stesso momento, con altro nello stage.
    #[must_use]
    pub fn with(&self, staged: StagedFile) -> Self {
        Self {
            staged,
            ..self.clone()
        }
    }

    /// Le versioni fra cui scegliere, anche se il conflitto è già stato risolto. Quando l'operazione è finita git le
    /// ricorda ancora, ma non c'è più niente da scegliere: finirebbe nel prossimo commit.
    pub(crate) async fn versions(
        &self,
        git: &Git,
        repository: &RepositoryLayout,
    ) -> Result<StagedFile, GitError> {
        if self.staged.has_conflict() {
            return Ok(self.staged.clone());
        }
        let is_going_on =
            async { Ok(self.paused.is_some() || has_conflicts(git, repository).await?) };
        let resolved = StagedFile::read_resolved(git, repository, self.path());
        let (is_going_on, resolved) = tokio::try_join!(is_going_on, resolved)?;
        if is_going_on && !resolved.is_missing() {
            return Ok(resolved);
        }
        let reason = format!("{} is not in conflict", self.path());
        Err(GitError::Outdated { reason })
    }

    /// Cambia insieme lo stage e, con `put`, il file. Prima `git` si prenota lo stage: da lì in poi nessun altro lo può
    /// cambiare, e un commit che comincia proprio adesso non registra il file a metà strada. Se non è tutto come in
    /// questo momento non cambia nulla, e `put` non parte.
    ///
    /// Restituisce ciò che lo stage contiene alla fine. Se fallisce è come prima, ma `put` può essere già partito.
    pub(crate) async fn change(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        staging: &Staging,
        put: impl FnOnce() -> Result<(), GitError>,
    ) -> Result<StagedFile, GitError> {
        // Il file che arriva può essere un hook, o dire a git quali avviare: l'utente non lo ha ancora visto.
        git.beware_of_files([self.path().as_str()], Reach::OneCommand)?;
        let id_length = self.id_length(staging);
        let (mut put, mut wanted) = (Some(put), None);
        let give_up = Instant::now() + PATIENCE;
        loop {
            let decide = async |reservation: Reservation| {
                let now = Box::pin(Self::read(git.reader(), repository, self.path())).await?;
                if now != *self {
                    let path = self.path();
                    let reason = format!("the conflict of {path} has changed in the meantime");
                    return Err(GitError::Outdated { reason });
                }
                if put.is_some() {
                    reservation.confirm()?;
                }
                if let Some(put) = put.take() {
                    put()?;
                }
                let entries = match staging {
                    Staging::Entries(entries) => entries.clone(),
                    Staging::AsItIs => Box::pin(self.as_in_folder(git, repository)).await?,
                };
                let request = (entries != self.staged).then(|| entries.request(id_length));
                wanted = Some(entries);
                Ok(request)
            };
            let changed = change_entries(git, repository, id_length, decide).await;
            // Lo ha preso qualcun altro mentre il comando partiva.
            if matches!(changed, Err(GitError::Busy { .. })) && Instant::now() < give_up {
                continue;
            }
            let Some(wanted) = wanted else {
                let reason = format!("{} was not changed", self.path());
                return Err(changed.err().unwrap_or(GitError::Outdated { reason }));
            };
            if let Err(error) = changed {
                // Un comando può riuscire senza che si venga a sapere: com'è andata lo dice lo stage.
                let now = Self::read(git.reader(), repository, self.path()).await;
                let is_done =
                    wanted != self.staged && now.is_ok_and(|now| now == self.with(wanted.clone()));
                if !is_done {
                    return Err(error);
                }
            }
            refresh_if_possible(git, repository).await;
            return Ok(wanted);
        }
    }

    /// Le voci con cui git registrerebbe il file com'è adesso nella cartella.
    async fn as_in_folder(
        &self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
    ) -> Result<StagedFile, GitError> {
        // Lo stage vero è prenotato. Le voci si riscrivono: così git rilegge sempre il file, ma sa ancora che era
        // eseguibile e come finiscono le sue righe.
        let stage = copy_stage(repository)?;
        self.staged.restore_in(git, repository, &stage).await?;
        stage_file_in(git, repository, self.path(), &stage).await?;
        StagedFile::read_in(git.reader(), repository, self.path(), &stage).await
    }

    /// Dipende da come il repository identifica i suoi oggetti.
    fn id_length(&self, staging: &Staging) -> usize {
        const USUAL: usize = 40;
        let wanted = match staging {
            Staging::Entries(wanted) => wanted.entries(),
            Staging::AsItIs => &[],
        };
        let known = self.staged.entries().iter().chain(wanted);
        let mut known = known.map(|entry| entry.object.to_string());
        let head = self.head.commit().map(|commit| commit.to_string());
        let known = head.or_else(|| known.next());
        known.map_or(USUAL, |id| id.len())
    }
}
