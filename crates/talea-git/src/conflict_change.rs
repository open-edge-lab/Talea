//! Scelte su un file in conflitto: ciò che serve si prepara prima, poi file e stage cambiano insieme.

use std::time::Instant;

use talea_core::{ConflictSide, RepositoryLayout, Resolution};

use crate::chosen_versions::ChosenVersions;
use crate::conflict_state::ConflictState;
use crate::conflicts::{has_conflict_markers, settle};
use crate::error::GitError;
use crate::hashing::store_content;
use crate::new_file::{Exchange, NewFile};
use crate::registered::Registered;
use crate::replacing::saved_meanwhile;
use crate::runner::{ChangingGit, Git, PATIENCE};
use crate::staged_file::{BASE, Entry, OURS, SETTLED, StagedFile, THEIRS, refresh_if_possible};
use crate::stamps::Stamps;
use crate::version_merge::{Lines, is_file, merge_file};

/// Tutto è pronto, ma non è ancora cambiato nulla.
#[derive(Debug)]
pub struct ConflictChange {
    state: ConflictState,
    /// Che cosa conterrà lo stage.
    wanted: StagedFile,
    file: InFolder,
    /// Le versioni fra cui si è scelto, e come. Manca se il conflitto torna aperto.
    choice: Option<(StagedFile, Resolution)>,
}

/// Che cosa succede al file nella cartella.
#[derive(Debug)]
enum InFolder {
    Replaced(NewFile),
    /// Resta, ma dev'essere ancora quello che si è guardato.
    Seen,
    /// Resta, qualunque cosa contenga.
    Any,
}

/// Com'è rimasto un file in conflitto dopo un cambiamento.
#[derive(Debug)]
pub struct ChangedConflict {
    pub state: ConflictState,
    /// Quando è stato scritto il file nuovo. Manca se il file è rimasto com'era.
    pub written: Option<Stamps>,
}

/// Un cambiamento non riuscito. Lo stage è come prima, o come ce lo ha messo qualcun altro.
#[derive(Debug)]
pub struct Halfway {
    pub error: GitError,
    /// Vero se il file nuovo è stato nella cartella, anche solo per un istante. Un altro programma può averlo visto, e
    /// riscritto quando era già tornato quello di prima.
    pub was_shown: bool,
    /// Il file nuovo, se è già al suo posto.
    pub left: Option<Box<LeftFile>>,
}

/// Un file rimasto nella cartella senza che lo stage lo sappia.
#[derive(Debug)]
pub struct LeftFile {
    /// Quando è stato scritto.
    pub written: Stamps,
    /// Come lo stage doveva contenerlo.
    pub wanted: StagedFile,
}

impl ConflictChange {
    /// Tiene una delle due versioni, dove si scontrano: ciò che l'altra ha cambiato altrove resta. Se quella parte
    /// aveva eliminato il file, il file sparisce.
    pub async fn choosing(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        state: ConflictState,
        side: ConflictSide,
    ) -> Result<Self, GitError> {
        let conflict = state.versions(git.reader(), repository).await?;
        let settled = settle(git.reader(), repository, &conflict, side).await?;
        let resolution = match side {
            ConflictSide::Ours => Resolution::Ours,
            ConflictSide::Theirs => Resolution::Theirs,
        };
        Self::settling(git, repository, state, conflict, (settled, resolution)).await
    }

    pub(crate) async fn settling(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        state: ConflictState,
        conflict: StagedFile,
        (settled, resolution): (StagedFile, Resolution),
    ) -> Result<Self, GitError> {
        let registered = settled.version(SETTLED).map(Entry::registered);
        let file = NewFile::of(git, repository, state.path(), registered.as_ref()).await?;
        Ok(Self {
            state,
            wanted: settled,
            file: InFolder::Replaced(file),
            choice: Some((conflict, resolution)),
        })
    }

    /// Segna come risolto un conflitto, con ciò che il file contiene adesso. Se mostra ancora tutte e due le versioni
    /// si rifiuta: finirebbero così nel commit.
    pub async fn accepting(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        state: ConflictState,
    ) -> Result<Self, GitError> {
        let conflict = state.versions(git.reader(), repository).await?;
        // Dopo aver letto lo stato: se intanto comincia un altro conflitto, o si vede qui o se ne accorge `apply`.
        if has_conflict_markers(repository, state.path())? {
            let file = state.path().to_string();
            return Err(GitError::MarkersLeft { file });
        }
        // Prima di prenotare lo stage: con un file grande, o un filtro lento, resterebbe occupato a lungo.
        let wanted = state.as_in_folder(git, repository).await?;
        Ok(Self {
            state,
            wanted,
            file: InFolder::Seen,
            choice: Some((conflict, Resolution::Edited)),
        })
    }

    /// Riapre un conflitto: nello stage tornano le sue versioni, e nel file i segni con cui git le mostra insieme.
    pub async fn reopening(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        state: ConflictState,
    ) -> Result<Self, GitError> {
        let conflict = state.versions(git.reader(), repository).await?;
        let shown = show(git.reader(), repository, &conflict).await?;
        let file = NewFile::of(git, repository, state.path(), shown.as_ref()).await?;
        Ok(Self {
            state,
            wanted: conflict,
            file: InFolder::Replaced(file),
            choice: None,
        })
    }

    /// Torna a com'era in un altro momento della stessa operazione. Senza `file` quello che c'è va bene.
    pub fn going_back(state: ConflictState, staged: StagedFile, file: Option<NewFile>) -> Self {
        Self {
            state,
            wanted: staged,
            file: file.map_or(InFolder::Any, InFolder::Replaced),
            choice: None,
        }
    }

    /// `seen` è di prima che del file si facesse una copia: se da allora è stato salvato, non cambia nulla.
    pub async fn apply(
        self,
        git: &ChangingGit,
        repository: &RepositoryLayout,
        seen: &Stamps,
    ) -> Result<ChangedConflict, Halfway> {
        let Self {
            state,
            wanted,
            file,
            choice,
        } = self;
        let path = state.path();
        let journal = git.reader().journal();
        let give_up = Instant::now() + PATIENCE;
        let mut was_shown = false;
        let (changed, written) = loop {
            let mut exchange = None;
            let put = || {
                match &file {
                    InFolder::Replaced(file) => {
                        exchange = Some(file.put(journal, repository, path, seen)?);
                    }
                    InFolder::Seen if !seen.is_current(repository, path) => {
                        return Err(saved_meanwhile(&repository.root().join(path.as_str())));
                    }
                    InFolder::Seen | InFolder::Any => {}
                }
                Ok(())
            };
            let changed = state.change(git, repository, &wanted, put).await;
            was_shown |= exchange.is_some();
            if !matches!(changed, Err(GitError::Busy { .. })) {
                if changed.is_ok() {
                    exchange.as_mut().map(Exchange::finish);
                    refresh_if_possible(git, repository).await;
                }
                break (changed, exchange.and_then(Exchange::settle));
            }
            // Può essere un commit, che registrerebbe il file nuovo: prima torna quello di prima, poi si riprova.
            let left = exchange.and_then(|exchange| exchange.take_back().err());
            if left.is_some() || Instant::now() > give_up {
                break (changed, left);
            }
        };
        if let Err(error) = changed {
            let left = written.map(|written| Box::new(LeftFile { written, wanted }));
            return Err(Halfway {
                error,
                was_shown,
                left,
            });
        }
        if let Some((conflict, resolution)) = choice {
            let result = wanted.version(SETTLED).map(|entry| entry.object);
            let known = ChosenVersions::read(repository);
            let entries = conflict.entries();
            known.remember(repository, path.as_str(), entries, (resolution, result));
        }
        Ok(ChangedConflict {
            state: state.with(wanted),
            written,
        })
    }
}

/// Che cosa lascia git nella cartella finché non si sceglie: tutte e due le versioni o, se una parte lo ha eliminato,
/// quella dell'altra. Lo stesso programma del repository che le aveva unite non parte: potrebbe mostrarne una sola.
async fn show(
    git: &Git,
    repository: &RepositoryLayout,
    conflict: &StagedFile,
) -> Result<Option<Registered>, GitError> {
    let version = |number| conflict.version(number).map(Entry::registered);
    let (ours, theirs) = match (version(OURS), version(THEIRS)) {
        (Some(ours), Some(theirs)) => (ours, theirs),
        (ours, theirs) => return Ok(ours.or(theirs)),
    };
    if !is_file(&ours) || !is_file(&theirs) {
        return Ok(Some(ours));
    }
    let base = version(BASE).map(|base| base.object);
    let versions = [Some(ours.object), base, Some(theirs.object)];
    let merged = merge_file(git, repository, versions, None, Lines::OfReopening).await?;
    // Se non è testo git lascia la nostra.
    let Some(merged) = merged else {
        return Ok(Some(ours));
    };
    let object = store_content(git, repository, merged.content).await?;
    Ok(Some(Registered { object, ..ours }))
}
