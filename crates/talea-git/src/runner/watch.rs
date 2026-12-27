//! Attenzione a ciò che può partire: se cambia mentre si lavora, parte solo ciò che l'utente ha approvato.

use std::fmt::Debug;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use talea_core::{Program, RepositoryLayout};

use super::{ConfigOverride, Git};
use crate::programs::{Picture, ProgramSources, RepositoryPrograms, read_programs};
use crate::settings::hook_name;

/// Ciò che l'utente ha approvato.
pub trait Consent: Debug + Send + Sync {
    /// Vero se possono partire tutti.
    fn covers(&self, programs: &[Program]) -> bool;
}

/// Programmi di un repository com'erano l'ultima volta che si è guardato.
#[derive(Debug)]
pub(super) struct Watch {
    consent: Arc<dyn Consent>,
    seen: Mutex<Seen>,
}

#[derive(Debug)]
struct Seen {
    sources: ProgramSources,
    picture: Option<Picture>,
    has_hooks: bool,
    /// Nomi degli hook definiti nella configurazione, che git avvia anche se non ne trova altri.
    configured_hooks: Vec<String>,
}

impl Seen {
    fn of(repository: &RepositoryLayout, programs: &RepositoryPrograms) -> Self {
        let origins = programs.list.iter().map(|program| program.origin.as_str());
        Self {
            sources: programs.sources.clone(),
            picture: programs.sources.picture(repository),
            has_hooks: programs.has_hooks,
            configured_hooks: origins.filter_map(hook_name).map(str::to_owned).collect(),
        }
    }
}

impl Watch {
    pub fn new(
        repository: &RepositoryLayout,
        programs: &RepositoryPrograms,
        consent: Arc<dyn Consent>,
    ) -> Self {
        let seen = Seen::of(repository, programs).into();
        Self { consent, seen }
    }

    fn seen(&self) -> MutexGuard<'_, Seen> {
        // Dentro c'è un solo valore, sempre valido.
        self.seen.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn sources(&self) -> ProgramSources {
        self.seen().sources.clone()
    }

    pub fn has_hooks(&self) -> bool {
        self.seen().has_hooks
    }

    fn configured_hooks(&self) -> Vec<String> {
        self.seen().configured_hooks.clone()
    }

    fn has_changed(&self, repository: &RepositoryLayout) -> bool {
        let seen = self.seen();
        let now = seen.sources.picture(repository);
        now.is_none() || now != seen.picture
    }
}

impl Git {
    /// Da chiamare prima di ogni comando con cui potrebbe partire qualcosa. Se i file da cui dipendono i
    /// programmi sono cambiati li rilegge, e quelli che l'utente non ha approvato da qui in poi restano
    /// spenti.
    ///
    /// Non può fallire: se non si riesce a sapere che cosa può partire, non parte più nulla.
    pub(super) async fn look_again(&self, repository: &RepositoryLayout) {
        let Some(watch) = &self.watch else {
            return;
        };
        let is_silent = !self.runs_hooks() && !self.runs_filters();
        if is_silent || !watch.sources().can_change() || !watch.has_changed(repository) {
            return;
        }
        // Sono letture, che a loro volta potrebbero voler guardare.
        let programs = match Box::pin(read_programs(self, repository)).await {
            Ok(programs) => programs,
            Err(error) => {
                tracing::warn!(%error, "the programs of the repository are unknown: none runs");
                self.silence_everything();
                return;
            }
        };
        *watch.seen() = Seen::of(repository, &programs);
        let (hooks, others): (Vec<_>, Vec<_>) =
            programs.list.into_iter().partition(Program::is_hook);
        if !watch.consent.covers(&others) {
            // Con delle impostazioni sconosciute nemmeno un hook approvato fa ciò che l'utente si aspetta.
            tracing::info!("the settings changed: nothing runs until the user has seen them");
            self.silence_everything();
        } else if !watch.consent.covers(&hooks) {
            tracing::info!("the hooks changed: none runs until the user has seen them");
            self.silence_hooks();
        }
    }

    /// Impostazioni con cui non partono nemmeno gli hook definiti nella configurazione, che le versioni di git
    /// precedenti alla 2.54 non conoscono.
    pub(super) fn without_configured_hooks(&self) -> Vec<ConfigOverride> {
        let names = self.watch.as_ref().map(|watch| watch.configured_hooks());
        let disabled = |name: String| ConfigOverride {
            key: format!("hook.{name}.enabled"),
            value: "false".into(),
        };
        names.into_iter().flatten().map(disabled).collect()
    }

    pub(super) fn silence_hooks(&self) {
        self.permissions.hooks.store(false, Ordering::Relaxed);
    }

    fn silence_everything(&self) {
        self.silence_hooks();
        self.permissions.filters.store(false, Ordering::Relaxed);
    }
}
