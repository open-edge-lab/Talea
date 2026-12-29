//! File che un repository fa unire a un programma suo, indicato con l'attributo `merge`.
//!
//! Quel programma può tenere una versione sola, come fa chi scrive `merge=ours`. Fra due commit va bene: l'altra resta
//! nella storia. Una modifica non ancora registrata invece non è in nessun altro posto, e sparirebbe senza dirlo: la si
//! unisce sempre riga per riga.

use std::collections::BTreeSet;

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::paused::read_autostashes;
use crate::runner::{ConfigOverride, Git};
use crate::settings::{Setting, merge_driver, read_settings};

/// Come si chiamano, dove si scontrano, la versione corrente, quella di partenza e l'altra.
pub(crate) type Labels = [&'static str; 3];

/// Quelli di git quando riprende uno stash.
pub(crate) const OF_STASH: Labels = ["Updated upstream", "Stash base", "Stashed changes"];

/// Quelli di git quando mostra di nuovo un conflitto.
pub(crate) const OF_CONFLICT: Labels = ["ours", "base", "theirs"];

/// Impostazioni da aggiungere a un comando perché unisca riga per riga anche quei file. Nessuna, quasi sempre.
pub(crate) async fn merging_by_line(
    git: &Git,
    repository: &RepositoryLayout,
    labels: Labels,
) -> Result<Vec<ConfigOverride>, GitError> {
    let settings = read_settings(git, repository).await?;
    Ok(instead_of_drivers(&settings, labels))
}

/// Come [`merging_by_line`], per chi conosce già le impostazioni del repository.
pub(crate) fn instead_of_drivers(
    settings: &[Setting],
    [ours, base, theirs]: Labels,
) -> Vec<ConfigOverride> {
    let keys = settings.iter().map(|setting| &setting.key);
    let keys: BTreeSet<_> = keys.filter(|key| merge_driver(key).is_some()).collect();
    // Se non sono file di testo risponde con un errore: anche quello è un conflitto.
    let by_line = format!(
        "git merge-file --quiet --marker-size=%L -L '{ours}' -L '{base}' -L '{theirs}' %A %O %B \
         || exit 1"
    );
    let settings = keys.into_iter().map(|key| ConfigOverride {
        key: key.clone(),
        value: by_line.clone().into(),
    });
    settings.collect()
}

/// Come [`merging_by_line`], per un comando che concluderà un'unione cominciata dal terminale: alla fine git rimette le
/// modifiche locali che aveva messo da parte lui. Senza, nessuna impostazione.
pub(crate) async fn merging_autostash_by_line(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ConfigOverride>, GitError> {
    if read_autostashes(git, repository).await.is_empty() {
        return Ok(Vec::new());
    }
    merging_by_line(git, repository, OF_STASH).await
}

/// Vero se il repository dice con quale programma unire i file che portano questo valore dell'attributo. Se no git li
/// unisce riga per riga: è il caso di chi ha ricevuto gli attributi, ma non la configurazione.
pub(crate) async fn has_merge_driver(
    git: &Git,
    repository: &RepositoryLayout,
    name: &str,
) -> Result<bool, GitError> {
    let settings = read_settings(git, repository).await?;
    let mut drivers = settings.iter().filter_map(|it| merge_driver(&it.key));
    Ok(drivers.any(|known| known == name))
}
