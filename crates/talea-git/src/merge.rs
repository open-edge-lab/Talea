//! Unione di un altro branch in quello corrente.

use talea_core::{AnyBranch, CommitId, RepositoryLayout};

use crate::error::GitError;
use crate::foreseen_merge::{ForeseenMerge, STRATEGY};
use crate::rewrite::Rewrite;
use crate::runner::{ChangingGit, Git};

const COMMAND: &str = "merge";

/// Ultimi commit in comune fra quello corrente e un altro. Di solito uno. Nessuno se le due storie non si toccano, più
/// di uno se i due branch si sono già uniti fra loro: git allora tiene conto di tutti.
pub async fn read_merge_bases(
    git: &Git,
    repository: &RepositoryLayout,
    commit: CommitId,
) -> Result<Vec<CommitId>, GitError> {
    const COMMAND: &str = "merge-base";
    let arguments = ["--all", "HEAD", &commit.to_string()].map(str::to_owned);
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
/// nome con cui l'utente lo conosce. Il risultato, se c'è, è quello di [`crate::foresee_merge`].
pub async fn merge(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    branch: &AnyBranch,
    commit: CommitId,
    message: &str,
    foreseen: Option<&ForeseenMerge>,
) -> Result<Rewrite, GitError> {
    let strategy = foreseen.map(ForeseenMerge::as_strategy).transpose()?;
    let arguments = [
        "--no-ff",
        "--no-edit",
        // Il riepilogo dei file cambiati non lo leggerebbe nessuno, e su molti file costa parecchio.
        "--no-stat",
        // Le modifiche locali le mette da parte Talea: così valgono anche per i file nuovi.
        "--no-autostash",
        "-m",
        message,
        &commit.to_string(),
    ];
    // Con più di una strategia, fra un tentativo e l'altro git tornerebbe indietro.
    let name = strategy.as_ref().map_or("ort", |_| STRATEGY);
    let arguments = [format!("--strategy={name}")]
        .into_iter()
        .chain(arguments.map(str::to_owned));
    let mut change = git
        .change(repository, COMMAND, arguments)
        .leaving_nested_alone()
        .following_folders()
        .recorded_as(format!("merge {branch}"));
    if let Some(strategy) = &strategy {
        change = change.with_strategy(strategy);
    }
    let answer = change.answer().await?;
    if answer.stderr.contains("Not committing merge") {
        // Un hook non ha permesso il commit di unione.
        return Ok(answer.into_refusal());
    }
    if let (Some(strategy), Some(foreseen)) = (&strategy, foreseen)
        && answer.exit_code == Some(1)
        && foreseen.has_conflicts()
        && strategy.is_applied()
    {
        return Ok(Rewrite::Conflicts);
    }
    let rewrite = Rewrite::read(answer, COMMAND);
    if strategy.is_some() && matches!(rewrite, Ok(Rewrite::Blocked { .. })) {
        // Non è cambiato nulla, ma git crede che ci siano dei conflitti da risolvere.
        git.change(repository, COMMAND, ["--quit"]).run().await?;
    }
    rewrite
}

/// Messaggio che git scriverebbe per un'unione. A `git merge` si indica un commit, perché il nome del
/// branch potrebbe essere anche quello di un tag: il messaggio va quindi chiesto a parte.
pub async fn propose_merge_message(
    git: &Git,
    repository: &RepositoryLayout,
    branch: &AnyBranch,
    commit: CommitId,
) -> Result<String, GitError> {
    let kind = match branch {
        AnyBranch::Local { .. } => "branch",
        AnyBranch::Remote { .. } => "remote-tracking branch",
    };
    let description = format!("{commit}\t\t{kind} '{branch}' of .\n");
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
        ["--ff-only", "--no-stat", "--no-autostash", &commit],
    );
    let answer = change
        .recorded_as(format!("merge {branch}"))
        .answer()
        .await?;
    Rewrite::read(answer, COMMAND)
}
