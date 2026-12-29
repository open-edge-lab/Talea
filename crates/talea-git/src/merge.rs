//! Unione di un altro branch in quello corrente.

use talea_core::{AnyBranch, CommitId, RepositoryLayout};

use crate::conflicts::has_conflicts;
use crate::error::GitError;
use crate::foreseen_merge::{Ending, ForeseenMerge, Foresight, STRATEGY, has_moved, reason_only};
use crate::head::read_head;
use crate::movements::merge_action;
use crate::rewrite::Rewrite;
use crate::runner::{Answer, Change, ChangingGit, Git, index_lock};

const COMMAND: &str = "merge";

/// Ultimi commit in comune fra quello corrente e un altro. Di solito uno. Nessuno se le due storie non si toccano, più
/// di uno se i due branch si sono già uniti fra loro: git allora tiene conto di tutti.
pub async fn read_merge_bases(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<Vec<CommitId>, GitError> {
    read_common_commits(git, repository, "HEAD", commit).await
}

/// Lo stesso fra due commit qualsiasi: ciò che porta un branch comincia dal primo.
pub async fn read_common_commits_of(
    git: &Git,
    repository: &RepositoryLayout,
    one: CommitId,
    other: CommitId,
) -> Result<Vec<CommitId>, GitError> {
    read_common_commits(git, repository, &one.to_string(), other).await
}

async fn read_common_commits(
    git: &Git,
    repository: &RepositoryLayout,
    one: &str,
    other: CommitId,
) -> Result<Vec<CommitId>, GitError> {
    const COMMAND: &str = "merge-base";
    let arguments = ["--all", one, &other.to_string()].map(str::to_owned);
    let output = match git.reading(repository, COMMAND, arguments).output().await {
        // È la risposta prevista per due storie che non si toccano.
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => return Ok(Vec::new()),
        output => output?,
    };
    let output = String::from_utf8_lossy(&output);
    let bases = output.lines().map(CommitId::parse);
    bases
        .collect::<Option<_>>()
        .ok_or_else(|| GitError::InvalidOutput {
            command: COMMAND,
            reason: format!("unexpected answer {output:?}"),
        })
}

/// Unisce un commit con un commit di unione, anche quando al branch basterebbe avanzare. `branch` è il
/// nome con cui l'utente lo conosce.
pub async fn merge(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    branch: &AnyBranch,
    commit: CommitId,
    message: &str,
    foresight: &Foresight,
) -> Result<Rewrite, GitError> {
    let commit = commit.to_string();
    let merging = |strategy: Option<&str>| {
        let strategy = strategy.map(|name| format!("--strategy={name}"));
        let options = [
            "--no-ff",
            // Fra le impostazioni di un branch ci può essere il contrario, e allora l'unione resterebbe a metà.
            "--commit",
            "--no-squash",
            "--no-edit",
            // Il riepilogo dei file cambiati non lo leggerebbe nessuno, e su molti file costa parecchio.
            "--no-stat",
            // Se l'utente vuole l'elenco dei commit, nel messaggio c'è già.
            "--no-log",
            // Le modifiche locali le mette da parte Talea: così valgono anche per i file nuovi.
            "--no-autostash",
            "-m",
            message,
            &commit,
        ];
        let arguments = strategy.into_iter().chain(options.map(str::to_owned));
        git.change(repository, COMMAND, arguments)
            .leaving_nested_alone()
            .following_folders()
            .recorded_as(merge_action(branch))
    };
    match foresight {
        Foresight::Known(foreseen) => {
            write_foreseen(git, repository, merging(Some(STRATEGY)), foreseen).await
        }
        Foresight::LeftToGit {
            is_strategy_chosen, ..
        } => {
            // Con più di una, fra un tentativo e l'altro git tornerebbe indietro: a quella scelta dall'utente non se ne
            // aggiungono.
            let strategy = (!is_strategy_chosen).then_some("ort");
            let answer = merging(strategy).answer().await?;
            if answer.exit_code == Some(1) {
                if answer.stderr.contains("Not committing merge") {
                    return Ok(answer.into_refusal());
                }
                // Non tutte le strategie lo raccontano allo stesso modo.
                if has_conflicts(git.reader(), repository).await? {
                    return Ok(Rewrite::Conflicts);
                }
            }
            read_outcome(repository, answer)
        }
    }
}

/// Consegna a `git merge` un risultato già calcolato. Com'è andata lo dice la strategia: git confonde un conflitto con
/// un'unione che non è nemmeno cominciata.
async fn write_foreseen(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    merging: Change<'_>,
    foreseen: &ForeseenMerge,
) -> Result<Rewrite, GitError> {
    let strategy = foreseen.as_strategy(git.reader(), repository)?;
    let answer = merging.with_strategy(&strategy).answer().await;
    let ending = strategy.close();
    let answer = answer?;
    // Anche a chi viene fermato dall'utente il sistema può dare 1: allora git non ha fatto in tempo ad annunciare
    // l'unione.
    let is_announced = || repository.git_dir().join("MERGE_HEAD").exists();
    if answer.exit_code == Some(0) {
        let now = read_head(git.reader(), repository).await?.commit();
        return if has_succeeded(ending, now == Some(foreseen.start())) {
            Rewrite::read(answer, COMMAND)
        } else {
            Err(answer.into_failure(COMMAND))
        };
    }
    match (ending, answer.exit_code) {
        (Ending::Applied, Some(1)) if !is_announced() => Err(answer.into_failure(COMMAND)),
        (Ending::Applied, Some(1)) if foreseen.is_clean() => {
            // Un hook non ha permesso il commit.
            Ok(answer.into_refusal())
        }
        (Ending::Applied, Some(1)) => Ok(Rewrite::Conflicts),
        (Ending::Applied, _) => Err(answer.into_author_failure(COMMAND)),
        (ending, exit_code) => {
            if exit_code == Some(1) {
                let forgetting = git.change(repository, COMMAND, ["--quit"]);
                forgetting.without_stage().run().await?;
            }
            let answer = reason_only(answer);
            if has_moved(&answer) {
                let reason = answer.stderr;
                return Err(GitError::Outdated { reason });
            }
            // Git può lamentarsi della prenotazione, che però era nostra.
            if ending == Ending::GivenUp {
                return Rewrite::read(answer, COMMAND);
            }
            read_outcome(repository, answer)
        }
    }
}

/// Per git l'unione è riuscita. Su Windows però lo crede anche se la strategia è stata fermata, e allora il suo commit
/// scarta ciò che arrivava: conta ciò che ha dichiarato lei. Non la avvia solo se il branch conteneva già tutto, e
/// allora resta dov'era.
fn has_succeeded(ending: Ending, is_still_there: bool) -> bool {
    match ending {
        Ending::Applied => true,
        Ending::Unused => is_still_there,
        Ending::Excluded | Ending::GivenUp => false,
    }
}

/// Se un altro programma sta usando lo stage git non sempre lo dice: a volte parla solo di uno stash non riuscito, o
/// crede che ci siano dei conflitti.
fn read_outcome(repository: &RepositoryLayout, answer: Answer) -> Result<Rewrite, GitError> {
    let lock = index_lock(repository);
    let is_busy = || lock.symlink_metadata().is_ok() || answer.is_about_a_busy_stage();
    if answer.is_unexplained() && is_busy() {
        return Err(GitError::Busy { lock });
    }
    Rewrite::read(answer, COMMAND)
}

/// Che cosa si unisce, come lo racconta il messaggio del commit.
#[derive(Debug, Clone)]
pub enum MergeSource {
    Branch(AnyBranch),
    /// Un branch appena ricevuto.
    Pulled {
        name: String,
        /// Indirizzo del remoto, senza password.
        url: String,
    },
}

impl MergeSource {
    /// Come lo descrive git prima di comporre un messaggio.
    fn describe(&self, commit: CommitId) -> String {
        let (kind, name, place) = match self {
            Self::Branch(branch @ AnyBranch::Local { .. }) => ("branch", branch.to_string(), "."),
            Self::Branch(branch) => ("remote-tracking branch", branch.to_string(), "."),
            Self::Pulled { name, url } => {
                let url = url.trim_end_matches('/');
                let url = url.strip_suffix(".git").unwrap_or(url);
                ("branch", name.clone(), url)
            }
        };
        format!("{commit}\t\t{kind} '{name}' of {place}\n")
    }
}

/// Messaggio che git scriverebbe per un'unione. A `git merge` si indica un commit, perché il nome del
/// branch potrebbe essere anche quello di un tag: il messaggio va quindi chiesto a parte.
pub async fn propose_merge_message(
    git: &Git,
    repository: &RepositoryLayout,
    source: &MergeSource,
    commit: CommitId,
) -> Result<String, GitError> {
    let description = source.describe(commit);
    let reading = git.reading(repository, "fmt-merge-msg", [""; 0]);
    let output = reading.about(description.into_bytes()).output().await?;
    Ok(String::from_utf8_lossy(&output).trim_end().to_owned())
}

/// Porta il branch corrente a un commit che ne è la continuazione.
pub async fn fast_forward(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    branch: &AnyBranch,
    commit: CommitId,
) -> Result<Rewrite, GitError> {
    let commit = commit.to_string();
    let change = git.change(
        repository,
        COMMAND,
        [
            "--ff-only",
            "--no-squash",
            "--no-stat",
            "--no-autostash",
            &commit,
        ],
    );
    let answer = change.recorded_as(merge_action(branch)).answer().await?;
    Rewrite::read(answer, COMMAND)
}

#[cfg(test)]
mod tests {
    use super::has_succeeded;
    use crate::foreseen_merge::Ending;

    #[test]
    fn a_merge_that_nobody_wrote_did_not_succeed() {
        for (ending, is_still_there, expected) in [
            (Ending::Applied, false, true),
            // C'era già tutto.
            (Ending::Unused, true, true),
            // La shell è caduta prima di cominciare.
            (Ending::Unused, false, false),
            (Ending::Excluded, false, false),
            (Ending::GivenUp, false, false),
        ] {
            let found = has_succeeded(ending, is_still_there);
            assert_eq!(found, expected, "{ending:?}, still there: {is_still_there}");
        }
    }
}
