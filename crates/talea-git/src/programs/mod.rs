//! Tutto ciò che git può avviare lavorando su un repository: hook, filtri, firme, e le impostazioni che
//! possono far partire altro.

mod hooks;
mod paused;
mod places;
mod sources;

use std::collections::BTreeMap;

use talea_core::{Program, ProgramKind, RepositoryLayout};

use self::hooks::read_hooks;
use self::paused::read_paused_programs;
use self::places::SourcePlace;
pub(crate) use self::sources::{Affected, Picture, ProgramSources};
use crate::error::GitError;
use crate::runner::Git;
use crate::settings::{
    PossibleSettings, Setting, delegates_merges, is_harmless, names_a_program,
    read_possible_settings,
};

/// Programmi di un repository, e da che cosa dipendono.
#[derive(Debug, Default)]
pub struct RepositoryPrograms {
    /// Prima quelli scelti dal repository. Fra quelli dell'utente ci sono solo i programmi veri e propri.
    pub list: Vec<Program>,
    pub(crate) sources: ProgramSources,
}

impl RepositoryPrograms {
    /// Vero se possono cambiare scrivendo dei file di lavoro.
    pub fn can_change(&self) -> bool {
        self.sources.can_change()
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
    let included = included.iter();
    let sources = ProgramSources {
        hooks,
        settings: included
            .filter_map(|file| SourcePlace::of(repository, file))
            .collect(),
        are_merges_delegated: settings
            .iter()
            .any(|setting| delegates_merges(&setting.key, &setting.value)),
    };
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
    Ok(RepositoryPrograms {
        list: programs.filter(is_active).collect(),
        sources,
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
