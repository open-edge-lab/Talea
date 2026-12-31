//! Tutto ciò che git può avviare lavorando su un repository: hook, filtri, firme, e le impostazioni e i collegamenti
//! che possono far partire altro.

mod hooks;
mod links;
mod paused;
mod places;
mod sources;

use std::collections::BTreeMap;

use talea_core::{Program, ProgramKind, RepositoryLayout};

use self::hooks::read_hooks;
use self::links::read_links;
use self::paused::read_paused_programs;
use self::places::SourcePlace;
pub(crate) use self::sources::{Affected, Picture, ProgramSources};
use crate::error::GitError;
use crate::runner::Git;
use crate::settings::{
    PossibleSettings, Setting, delegates_merges, is_harmless, is_off_when_empty, names_a_program,
    read_possible_settings,
};

/// Programmi di un repository, e da che cosa dipendono.
#[derive(Debug, Default)]
pub struct RepositoryPrograms {
    /// Prima quelli scelti dal repository. Fra quelli dell'utente ci sono solo i programmi veri e propri.
    pub list: Vec<Program>,
    /// Vero se un commit può avviare degli hook, del repository o dell'utente.
    pub(crate) has_hooks: bool,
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
    let hooks = read_hooks(git, repository, &settings).await?;
    let paused = read_paused_programs(git, repository).await?;
    let included = included.iter();
    let sources = ProgramSources {
        hooks: hooks.places,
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
        .chain(hooks.list)
        .chain(paused)
        .chain(read_links(repository))
        .chain(inherited.into_values().map(from_setting));
    let is_off =
        |program: &Program| program.command.is_empty() && is_off_when_empty(&program.origin);
    let list: Vec<_> = programs.filter(|program| !is_off(program)).collect();
    Ok(RepositoryPrograms {
        has_hooks: hooks.is_own_folder || list.iter().any(Program::is_hook),
        list,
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
