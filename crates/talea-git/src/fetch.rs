//! Scaricare ciò che c'è di nuovo in un remoto.

mod displaced;
mod download;
mod followed;
mod keeping;
mod listed;
mod new_tags;
mod places;
mod removing;
mod rules;
mod single;
mod tags;
mod writing;

use talea_core::{CommitId, ReferenceName, RepositoryLayout};

use self::download::{Download, Wanted};
pub use self::followed::fetch_followed;
use self::new_tags::note_commits;
pub use self::places::Arrived;
pub(crate) use self::rules::usual_names;
pub use self::single::fetch_branch;
use crate::error::GitError;
use crate::network_failure::network_failure;
use crate::object_id::ObjectId;
use crate::runner::{ChangingGit, Network};
use crate::work_file::IS_CASE_IGNORED;

const COMMAND: &str = "fetch";

/// Scarica i commit nuovi di un remoto e aggiorna ciò che si sa dei suoi branch. I branch dell'utente e i suoi file
/// non cambiano. `remote` è fra quelli di [`crate::read_remotes`].
pub async fn fetch(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    network: &Network,
) -> Result<(), GitError> {
    let download = Download {
        git,
        repository,
        remote,
        network,
    };
    download.fetch_all().await
}

/// Come [`fetch`], la prima volta: anche i tag che non portano a nessun branch. `main` è il branch principale del
/// remoto, se si sa.
pub async fn fetch_everything(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    main: Option<&ReferenceName>,
    network: &Network,
) -> Result<(), GitError> {
    let download = Download {
        git,
        repository,
        remote,
        network,
    };
    let wanted = Wanted {
        all_tags: true,
        main,
    };
    download.fetch_as(wanted).await
}

impl Download<'_> {
    async fn fetch_all(&self) -> Result<(), GitError> {
        self.fetch_as(Wanted::default()).await
    }

    /// Dove il disco distingue ogni nome basta git, con un collegamento solo.
    async fn fetch_as(&self, wanted: Wanted<'_>) -> Result<(), GitError> {
        if IS_CASE_IGNORED || !self.let_git_do_it(wanted.all_tags).await? {
            return self.run(wanted).await;
        }
        // Se qualcuno era rimasto fuori, adesso c'è.
        self.network.names().forget(self.repository, self.remote);
        Ok(())
    }

    /// Falso se non è riuscito a scrivere qualche nome: per esempio perché dove c'era un branch ora nel remoto c'è una
    /// cartella.
    async fn let_git_do_it(&self, all_tags: bool) -> Result<bool, GitError> {
        let fixed = [
            "--progress",
            // Chi lavora anche dal terminale può averci lasciato qualcosa da unire.
            "--no-write-fetch-head",
        ];
        let tags = all_tags.then_some("--tags");
        let named = ["--end-of-options", self.remote];
        let arguments = fixed.into_iter().chain(tags).chain(named);
        let change = self.git.change(self.repository, COMMAND, arguments);
        let answer = change.over(self.network).answer().await?;
        match answer.exit_code {
            Some(0) => Ok(true),
            Some(1 | -1 | 255) => Ok(false),
            _ => Err(network_failure(answer, COMMAND)),
        }
    }
}

/// Scarica dei commit precisi, con tutto ciò che serve a leggerli. Nessun branch ci porta: dopo qualche settimana, se
/// nessuno li ha voluti, git li elimina. `place` è un remoto o un indirizzo.
pub async fn fetch_commits(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    place: &str,
    commits: &[CommitId],
    network: &Network,
) -> Result<(), GitError> {
    let fixed = [
        "--progress",
        "--no-write-fetch-head",
        "--no-tags",
        "--end-of-options",
        place,
    ];
    let named = commits.iter().map(ToString::to_string);
    let arguments = fixed.map(str::to_owned).into_iter().chain(named);
    let change = git.change(repository, COMMAND, arguments);
    let answer = change.over(network).answer().await?;
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    let new = commits.iter().copied().map(ObjectId::of_commit).collect();
    note_commits(git, repository, network, &new).await;
    Ok(())
}

/// Vero se nel remoto c'è un branch, o un tag, con quel nome completo.
pub async fn is_in_remote(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    remote: &str,
    name: &str,
    network: &Network,
) -> Result<bool, GitError> {
    const COMMAND: &str = "ls-remote";
    let change = git.change(repository, COMMAND, ["--end-of-options", remote, name]);
    let answer = change.over(network).answer().await?;
    if answer.exit_code != Some(0) {
        return Err(network_failure(answer, COMMAND));
    }
    // Cerca anche i nomi che finiscono così.
    let output = String::from_utf8_lossy(&answer.stdout);
    let mut names = output.lines().filter_map(|line| line.split_once('\t'));
    Ok(names.any(|(_, found)| found == name))
}
