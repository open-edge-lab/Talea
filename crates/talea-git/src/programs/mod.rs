//! Tutto ciò che git può avviare lavorando su un repository: hook, filtri, firme, e le impostazioni che
//! possono far partire altro.

mod hooks;
mod paused;

use std::collections::BTreeMap;

use talea_core::{Program, ProgramKind, RepositoryLayout};

pub use self::hooks::HooksPlace;
use self::hooks::read_hooks;
use self::paused::read_paused_programs;
use crate::error::GitError;
use crate::runner::Git;
use crate::settings::{
    PossibleSettings, Setting, is_harmless, names_a_program, read_possible_settings,
};

/// Programmi di un repository, e da che cosa dipendono.
#[derive(Debug)]
pub struct RepositoryPrograms {
    /// Prima quelli scelti dal repository. Fra quelli dell'utente ci sono solo i programmi veri e propri.
    pub list: Vec<Program>,
    pub hooks: HooksPlace,
    /// Vero se una parte della configurazione è un file di lavoro, che cambia passando a un altro commit.
    pub has_tracked_settings: bool,
}

impl RepositoryPrograms {
    /// Vero se passando a un altro commit possono cambiare.
    pub fn can_change(&self) -> bool {
        self.has_tracked_settings || self.hooks != HooksPlace::Fixed
    }
}

/// Programmi che possono partire adesso, o appena cambia qualcosa: un altro branch, un'altra cartella di
/// lavoro, il passo successivo di un'operazione in pausa.
pub async fn read_programs(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<RepositoryPrograms, GitError> {
    let PossibleSettings { settings, included } = read_possible_settings(git, repository).await?;
    let (found, hooks) = read_hooks(git, repository, &settings).await?;
    let paused = read_paused_programs(git, repository).await?;
    let (own, others): (Vec<_>, Vec<_>) = settings
        .into_iter()
        .partition(|setting| setting.is_from_repository);
    // Le impostazioni dell'utente cedono a quelle del repository con lo stesso nome, e fra loro vale
    // l'ultima. Di quelle del repository si mostrano tutti i valori: potrebbe averne nascosto uno.
    let mut inherited: BTreeMap<_, _> = others
        .into_iter()
        .filter(|setting| names_a_program(&setting.key, &setting.value))
        .map(|setting| (setting.key.clone(), setting))
        .collect();
    inherited.retain(|key, _| own.iter().all(|setting| setting.key != *key));
    let own = own.into_iter();
    let own = own.filter(|setting| !is_harmless(&setting.key, &setting.value));
    let programs = own
        .map(from_setting)
        .chain(found)
        .chain(paused)
        .chain(inherited.into_values().map(from_setting));
    // Un valore vuoto spegne il programma.
    let is_active =
        |program: &Program| program.kind == ProgramKind::Setting || !program.command.is_empty();
    let root = repository.root();
    Ok(RepositoryPrograms {
        list: programs.filter(is_active).collect(),
        hooks,
        has_tracked_settings: included
            .iter()
            .any(|file| file.starts_with(root) && !file.starts_with(repository.git_dir())),
    })
}

fn from_setting(setting: Setting) -> Program {
    let kind = if names_a_program(&setting.key, &setting.value) {
        ProgramKind::Program
    } else {
        ProgramKind::Setting
    };
    Program {
        kind,
        origin: setting.key,
        command: setting.value,
        version: None,
        is_from_repository: setting.is_from_repository,
    }
}
