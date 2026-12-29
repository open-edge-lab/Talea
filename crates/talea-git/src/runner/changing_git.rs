//! Git che può modificare un repository, e ciò che può ancora avviare.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use talea_core::RepositoryLayout;

use super::watch::{Consent, Watch};
use super::{Git, Permissions};
use crate::error::GitError;
use crate::programs::{Affected, ProgramSources, RepositoryPrograms};
use crate::unregistered::StrippingFilters;

/// Git con cui si può modificare un repository: hook, filtri e firme lavorano come dal terminale.
///
/// Prima di ogni comando si accorge se i file di lavoro da cui dipendono i programmi sono cambiati. Resta da
/// dirgli quali file arrivano durante un comando, con [`Self::beware_of`].
#[derive(Debug, Clone)]
pub struct ChangingGit {
    pub(super) git: Git,
    /// Filtri per cui, sostituendo un file, si può perdere qualcosa che git non registra.
    stripping: Arc<StrippingFilters>,
}

/// Chi legge le impostazioni, mentre si scrivono dei file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Un comando solo, che le ha già lette quando è partito.
    OneCommand,
    /// Anche altri comandi, che git lancia da sé dopo aver scritto i file, o che servono a finire il lavoro.
    ManyCommands,
}

impl Git {
    /// Copia con cui modificare un repository: i suoi programmi possono partire. Solo se non ne ha, o se
    /// l'utente ha detto di fidarsi: `consent` ricorda di che cosa.
    pub fn for_changes(
        &self,
        repository: &RepositoryLayout,
        programs: &RepositoryPrograms,
        consent: Arc<dyn Consent>,
    ) -> ChangingGit {
        let permissions = Permissions {
            filters: true.into(),
            hooks: true.into(),
            ..Permissions::default()
        };
        ChangingGit {
            git: Self {
                watch: Some(Watch::new(repository, programs, consent).into()),
                ..self.with(permissions)
            },
            stripping: Arc::new(StrippingFilters::among(&programs.list)),
        }
    }
}

impl ChangingGit {
    /// Per le letture che accompagnano una modifica: restano protette come tutte le altre.
    pub fn reader(&self) -> &Git {
        &self.git
    }

    pub fn stripping_filters(&self) -> &StrippingFilters {
        &self.stripping
    }

    /// Vero se l'utente ha approvato le impostazioni con cui git legge e scrive i file. Possono non esserlo
    /// più dopo essere passati a un altro commit: allora è meglio non toccarne altri.
    pub async fn is_trusted(&self, repository: &RepositoryLayout) -> bool {
        self.git.look_again(repository).await;
        self.git.runs_filters()
    }

    /// Vero se un commit può avviare degli hook.
    pub fn may_run_hooks(&self) -> bool {
        self.git.runs_hooks()
            && self
                .git
                .watch
                .as_ref()
                .is_some_and(|watch| watch.has_hooks())
    }

    /// File di lavoro da cui dipende che cosa può partire. Niente se non ce ne sono: è così quasi sempre.
    pub(crate) fn sources(&self) -> Option<ProgramSources> {
        let sources = self.git.watch.as_ref()?.sources();
        sources.can_change().then_some(sources)
    }

    /// Da chiamare prima di un comando che scrive dei file presi dai dati di git. Se da loro dipendono gli
    /// hook non ne parte nessuno: potrebbero essere altri, che l'utente non ha ancora visto.
    ///
    /// Fallisce se cambierebbero delle impostazioni che altri comandi leggerebbero subito.
    pub fn beware_of_files<'a>(
        &self,
        names: impl IntoIterator<Item = &'a str>,
        reach: Reach,
    ) -> Result<(), GitError> {
        match self.sources() {
            Some(sources) => self.beware_of_changes(sources.affected_by(names), reach),
            None => Ok(()),
        }
    }

    /// Una cartella di lavoro nuova ha gli hook del suo commit, che possono non essere quelli di questa.
    pub(crate) fn beware_of_new_folder(&self) {
        if self
            .sources()
            .is_some_and(|sources| sources.affected_by_anything().hooks)
        {
            self.git.silence_hooks();
        }
    }

    pub(crate) fn beware_of_changes(
        &self,
        affected: Affected,
        reach: Reach,
    ) -> Result<(), GitError> {
        if affected.settings && reach == Reach::ManyCommands {
            return Err(GitError::SettingsWouldChange);
        }
        if affected.hooks || affected.settings {
            tracing::info!("the hooks may change: none runs until the user has seen them");
            self.git.silence_hooks();
        }
        Ok(())
    }

    /// Da qui in poi le unioni portano i file nuovi nelle cartelle che l'altro branch ha rinominato, come
    /// chiede la configurazione dell'utente. Solo dopo aver controllato che lì non ne coprano altri.
    pub fn follow_folders(&self) {
        let permissions = &self.git.permissions;
        permissions.followed_folders.store(true, Ordering::Relaxed);
    }

    pub(crate) fn follows_folders(&self) -> bool {
        self.git
            .permissions
            .followed_folders
            .load(Ordering::Relaxed)
    }

    /// Da qui in poi i file nuovi restano nella loro cartella.
    pub(crate) fn leave_folders(&self) {
        let permissions = &self.git.permissions;
        permissions.followed_folders.store(false, Ordering::Relaxed);
    }
}
