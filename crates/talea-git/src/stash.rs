//! Modifiche messe da parte.

mod absent;
mod content;
mod create;
mod left_out;
mod settle;

use std::collections::BTreeSet;

use talea_core::{CommitId, RepositoryLayout};

pub use self::absent::find_absent;
pub use self::create::{StashContent, create_stash, prepare_stash};
pub use self::left_out::{LeftOut, write_left_out};
pub use self::settle::{Settled, StashVersions, settle_choices, settle_stash};
use crate::arrivals::Arrival;
use crate::commit::read_commit;
use crate::comparison::compare;
use crate::conflicts::has_conflicts;
use crate::error::GitError;
use crate::merging_by_line::{OF_STASH, instead_of_drivers};
use crate::named_references::NamedReference;
use crate::rewrite::Rewrite;
use crate::runner::{ChangingGit, ConfigOverride, Git};
use crate::settings::{is_sparse, read_settings};

const COMMAND: &str = "stash";
const LATEST: &str = "refs/stash";

/// Com'è andato il ritorno di uno stash.
#[derive(Debug)]
pub struct Reapplied {
    pub rewrite: Rewrite,
    /// Falso se di un file era in stage una versione diversa da quella sul disco, e non ci è tornata: resta
    /// solo nello stash.
    pub is_whole: bool,
    /// Vero se è rimasto da parte solo qualche file nuovo, perché ne è arrivato un altro con lo stesso nome.
    pub lacks_only_new: bool,
    /// Vero se può aver lasciato dei file fuori dal disco senza dirlo: vedi [`write_left_out`].
    pub is_sparse: bool,
}

/// Ciò che serve sapere prima di rimettere uno stash nella cartella.
#[derive(Debug)]
pub struct StashRules {
    stash: CommitId,
    /// Le due versioni di un file si uniscono riga per riga, mai con un programma del repository.
    by_line: Vec<ConfigOverride>,
    is_sparse: bool,
}

impl StashRules {
    /// Da leggere subito prima. Gli hook che lo stash porta con sé, e che nessuno ha ancora visto, non partiranno.
    pub async fn read(
        git: &ChangingGit,
        repository: &RepositoryLayout,
        stash: CommitId,
    ) -> Result<Self, GitError> {
        let arriving = [Arrival::Stash { stash }];
        let (settings, ()) = tokio::try_join!(
            read_settings(git.reader(), repository),
            git.beware_of(repository, &arriving),
        )?;
        Ok(Self {
            stash,
            by_line: instead_of_drivers(&settings, OF_STASH),
            is_sparse: is_sparse(&settings),
        })
    }
}

/// Rimette nella cartella di lavoro delle modifiche messe da parte, che restano comunque nell'elenco.
///
/// Se può rimette in stage ciò che lo era. Se no lo stage non cambia.
pub async fn apply_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    rules: &StashRules,
) -> Result<Reapplied, GitError> {
    let StashRules {
        stash,
        by_line,
        is_sparse,
    } = rules;
    let apply = async |options: &[&str]| {
        let stash = stash.to_string();
        // Senza `--quiet` alla fine git elencherebbe le modifiche locali: per farlo entra nei repository
        // che si trovano in questo, e avvierebbe i loro programmi.
        let options = ["apply", "--quiet"].iter().chain(options);
        let arguments = options.map(|option| (*option).to_owned()).chain([stash]);
        // Uno scontro che git ha già visto lo risolve da sé, come l'altra volta: deve almeno dirlo.
        git.change(repository, COMMAND, arguments)
            .with_settings(by_line)
            .with_setting("rerere.autoUpdate", "false".to_owned())
            .answer()
            .await
    };
    let mut answer = apply(&["--index"]).await?;
    let mut is_whole = true;
    if answer.stderr.contains("Try without --index") {
        // Senza dirlo, con `stash.index` acceso lo rifarebbe uguale.
        answer = apply(&["--no-index"]).await?;
        is_whole = !has_two_versions(git.reader(), repository, *stash).await?;
    }
    // Un file nuovo al posto di uno che ora esiste: git lo scrive solo così.
    let taken = answer.stderr.lines();
    let taken = taken.filter_map(|line| line.strip_suffix(" already exists, no checkout"));
    let files: Vec<_> = taken.map(str::to_owned).collect();
    let lacks_only_new = !files.is_empty();
    let rewrite = if lacks_only_new {
        Rewrite::Blocked { files }
    } else if answer.exit_code != Some(0) && has_conflicts(git.reader(), repository).await? {
        // Non scrive nemmeno se qualcosa è andato in conflitto.
        Rewrite::Conflicts
    } else {
        Rewrite::read(answer, COMMAND)?
    };
    Ok(Reapplied {
        rewrite,
        is_whole,
        lacks_only_new,
        is_sparse: *is_sparse,
    })
}

/// Vero se di un file lo stash contiene due versioni: quella in stage e, diversa, quella sul disco.
async fn has_two_versions(
    git: &Git,
    repository: &RepositoryLayout,
    stash: CommitId,
) -> Result<bool, GitError> {
    let (base, staged) = (format!("{stash}^1"), format!("{stash}^2"));
    let ready = compare(git, repository, &base, &staged).await?.into_names();
    let changed = compare(git, repository, &staged, &stash.to_string()).await?;
    Ok(!ready.is_disjoint(&changed.into_names()))
}

/// Toglie delle modifiche dall'elenco.
pub async fn drop_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
) -> Result<(), GitError> {
    let place = StashPlace::find(git.reader(), repository, stash).await?;
    drop_stash_at(git, repository, place).await
}

/// Il posto di uno stash nell'elenco. Vale finché non se ne aggiunge o non se ne toglie un altro.
#[derive(Debug, Clone, Copy)]
pub struct StashPlace {
    stash: CommitId,
    position: usize,
}

impl StashPlace {
    pub async fn find(
        git: &Git,
        repository: &RepositoryLayout,
        stash: CommitId,
    ) -> Result<Self, GitError> {
        let list = read_list(git, repository).await?;
        let position = list.iter().position(|known| *known == stash);
        let position = position.ok_or_else(|| GitError::Outdated {
            reason: format!("{stash} is no longer among the stashes"),
        })?;
        Ok(Self { stash, position })
    }
}

/// Come [`drop_stash`], se si sa già dov'è.
pub async fn drop_stash_at(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    StashPlace { stash, position }: StashPlace,
) -> Result<(), GitError> {
    let entry = format!("stash@{{{position}}}");
    let arguments = ["drop".to_owned(), entry];
    let output = git.change(repository, COMMAND, arguments).run().await?;
    match dropped(&String::from_utf8_lossy(&output)) {
        // Git le indica per posizione, che cambia a ogni aggiunta: se nel frattempo un altro programma ne ha
        // messe da parte altre, ha tolto quelle sbagliate.
        Some(wrong) if wrong != stash => {
            let message = read_commit(git.reader(), repository, wrong).await?.subject;
            store_stash(git, repository, wrong, &message).await?;
            Err(GitError::Outdated {
                reason: format!("{stash} moved among the stashes"),
            })
        }
        _ => Ok(()),
    }
}

/// `Dropped stash@{0} (1a2b…)`.
fn dropped(output: &str) -> Option<CommitId> {
    let (_, commit) = output.trim_end().strip_suffix(')')?.rsplit_once('(')?;
    CommitId::parse(commit)
}

/// Rimette nell'elenco delle modifiche che ne erano state tolte.
pub async fn store_stash(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    stash: CommitId,
    message: &str,
) -> Result<(), GitError> {
    let message = format!("--message={message}");
    let arguments = [
        "store".to_owned(),
        "--quiet".to_owned(),
        message,
        stash.to_string(),
    ];
    git.change(repository, COMMAND, arguments)
        .run()
        .await
        .map(drop)
}

/// Tutti gli stash, dal più recente.
pub async fn list_stashes(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<CommitId>, GitError> {
    let latest = NamedReference::read(git, repository, LATEST.to_owned()).await?;
    if latest.exists() {
        read_list(git, repository).await
    } else {
        Ok(Vec::new())
    }
}

/// Vero se uno stash c'è ancora. Quasi sempre è così: solo se no si controlla che ce ne siano.
pub async fn is_among_stashes(
    git: &Git,
    repository: &RepositoryLayout,
    stash: CommitId,
) -> Result<bool, GitError> {
    let list = match read_list(git, repository).await {
        Ok(list) => list,
        Err(_) => list_stashes(git, repository).await?,
    };
    Ok(list.contains(&stash))
}

/// L'elenco degli stash, se ce n'è almeno uno.
async fn read_list(git: &Git, repository: &RepositoryLayout) -> Result<Vec<CommitId>, GitError> {
    // `git stash list` avvierebbe un altro git, e una lettura non può avviare nulla.
    const COMMAND: &str = "rev-list";
    let arguments = ["--walk-reflogs", LATEST, "--"];
    let output = git.reading(repository, COMMAND, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    let stashes = output.lines().map(CommitId::parse);
    stashes
        .collect::<Option<_>>()
        .ok_or_else(|| GitError::InvalidOutput {
            command: COMMAND,
            reason: format!("unexpected answer {output:?}"),
        })
}

/// File che contiene, compresi quelli che allora erano nuovi.
pub async fn stash_files(
    git: &Git,
    repository: &RepositoryLayout,
    stash: CommitId,
) -> Result<BTreeSet<String>, GitError> {
    let arguments = [
        "show",
        "--include-untracked",
        "--name-only",
        "--no-renames",
        "--format=",
        "-z",
    ];
    let arguments = arguments.map(str::to_owned).into_iter();
    let arguments = arguments.chain([stash.to_string()]);
    let output = git.reading(repository, COMMAND, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}

#[cfg(test)]
mod tests {
    use super::dropped;

    #[test]
    fn the_dropped_stash_is_recognised() {
        let id = "a1".repeat(20);
        let output = format!("Dropped stash@{{0}} ({id})\n");
        assert_eq!(dropped(&output).unwrap().to_string(), id);
        assert_eq!(dropped(""), None);
    }
}
