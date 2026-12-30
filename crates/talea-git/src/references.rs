//! Lettura di branch, tag e modifiche messe da parte.

use std::collections::BTreeSet;

use talea_core::{
    CommitId, Head, LocalBranch, References, RemoteBranch, RepositoryLayout, Stash, Tag,
};

use crate::error::GitError;
use crate::runner::Git;
use crate::settings::{read_settings, split};
use crate::text::parse_time;
use crate::work_trees::read_work_trees;

const LOCAL: &str = "refs/heads/";
const REMOTE: &str = "refs/remotes/";
const TAG: &str = "refs/tags/";
const STASH: &str = "refs/stash";

const LIST: &str = "for-each-ref";
const LIST_FORMAT: &str = "--format=%(refname)%00%(objecttype)%00%(objectname)%00%(*objecttype)%00%(*objectname)%00%(upstream)%00%(symref)%00%(HEAD)";

pub async fn read_references(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<References, GitError> {
    let arguments = [LIST_FORMAT, LOCAL, REMOTE, TAG, STASH];
    let arguments = arguments.map(|argument| argument.trim_end_matches('/'));
    let list = git.reading(repository, LIST, arguments);
    let (list, work_trees, nested_remotes) = tokio::try_join!(
        list.output(),
        read_work_trees(git, repository),
        read_nested_remotes(git, repository),
    )?;
    let mut references = Listed {
        nested_remotes,
        ..Listed::default()
    };
    let mut has_stash = false;
    for line in String::from_utf8_lossy(&list).lines() {
        has_stash |= line.starts_with(STASH);
        references.add(line)?;
    }
    let stashes = if has_stash {
        read_stashes(git, repository).await?
    } else {
        Vec::new()
    };
    let head = match references.head {
        Some(head) => head,
        // Nessun branch dell'elenco è quello corrente: o deve ancora nascere, o non c'è.
        None => read_unlisted_head(git, repository).await?,
    };
    Ok(References {
        head,
        branches: references.branches,
        remote_branches: references.remote_branches,
        tags: references.tags,
        stashes,
        work_trees,
    })
}

/// Riferimenti ricavati dall'elenco di git.
#[derive(Debug, Default)]
struct Listed {
    /// Manca se il branch corrente non è fra quelli elencati.
    head: Option<Head>,
    branches: Vec<LocalBranch>,
    remote_branches: Vec<RemoteBranch>,
    tags: Vec<Tag>,
    nested_remotes: Vec<String>,
}

impl Listed {
    /// Aggiunge un riferimento all'elenco a cui appartiene. Quelli che non portano a un commit, come il
    /// tag di un file, non hanno posto nella storia.
    fn add(&mut self, line: &str) -> Result<(), GitError> {
        let fields: Vec<_> = line.split('\0').collect();
        let [
            name,
            kind,
            object,
            peeled_kind,
            peeled,
            upstream,
            symbolic,
            current,
        ] = fields.as_slice()
        else {
            return Err(unexpected(LIST, line));
        };
        let commit = match (*kind, *peeled_kind) {
            ("commit", _) => object,
            ("tag", "commit") => peeled,
            _ => return Ok(()),
        };
        let commit = parse_commit(LIST, commit)?;
        if let Some(name) = name.strip_prefix(LOCAL) {
            if *current == "*" {
                let name = name.to_owned();
                self.head = Some(Head::Branch { name, commit });
            }
            self.branches.push(LocalBranch {
                name: name.to_owned(),
                commit,
                upstream: short_name(upstream),
            });
        } else if let Some(name) = name.strip_prefix(TAG) {
            self.tags.push(Tag {
                name: name.to_owned(),
                commit,
            });
        } else if let Some((remote, name)) = name
            .strip_prefix(REMOTE)
            .and_then(|name| split_remote(name, &self.nested_remotes))
            // `origin/HEAD` è solo un altro nome del branch principale.
            .filter(|_| symbolic.is_empty())
        {
            self.remote_branches.push(RemoteBranch {
                remote: remote.to_owned(),
                name: name.to_owned(),
                commit,
            });
        }
        Ok(())
    }
}

/// Divide il nome di un remoto da quello di un suo branch.
fn split_remote<'n>(name: &'n str, nested: &[String]) -> Option<(&'n str, &'n str)> {
    let nested = nested.iter().find_map(|remote| {
        let branch = name.strip_prefix(remote.as_str())?.strip_prefix('/')?;
        Some((&name[..remote.len()], branch))
    });
    nested.or_else(|| name.split_once('/'))
}

/// I remoti con una `/` nel nome, come `team/fork`: per gli altri quello che la precede basta. Sono così rari che di
/// solito si capisce guardando la configurazione che non ce ne sono, senza chiederlo a git.
async fn read_nested_remotes(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<String>, GitError> {
    let content = std::fs::read_to_string(repository.common_dir().join("config"));
    let has_any = content.unwrap_or_default().lines().any(|line| {
        let line = line.trim_start().to_ascii_lowercase();
        line.starts_with("[remote ") && line.contains('/')
    });
    if !has_any {
        return Ok(Vec::new());
    }
    // In un'allocazione a sé: è grande, e di solito non serve.
    let settings = Box::pin(read_settings(git, repository)).await?;
    let names = settings
        .iter()
        .filter_map(|setting| match split(&setting.key) {
            ("remote", Some(name), _) if name.contains('/') => Some(name.to_owned()),
            _ => None,
        });
    let names: BTreeSet<_> = names.collect();
    Ok(names.into_iter().collect())
}

/// `refs/remotes/origin/main` diventa `origin/main`, `refs/heads/main` diventa `main`.
fn short_name(reference: &str) -> Option<String> {
    [REMOTE, LOCAL]
        .iter()
        .find_map(|prefix| reference.strip_prefix(prefix))
        .map(str::to_owned)
}

/// Dove si trova la cartella di lavoro quando non è su un branch che ha già dei commit.
async fn read_unlisted_head(git: &Git, repository: &RepositoryLayout) -> Result<Head, GitError> {
    let name = git.reading(repository, "symbolic-ref", ["--quiet", "HEAD"]);
    match name.output().await {
        Ok(output) => {
            let name = String::from_utf8_lossy(&output).trim_end().to_owned();
            let name = short_name(&name).unwrap_or(name);
            Ok(Head::Unborn { name })
        }
        // Con `--quiet` è la risposta prevista quando HEAD non è un branch.
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => Ok(Head::Detached {
            commit: read_detached_commit(git, repository).await?,
        }),
        Err(error) => Err(error),
    }
}

async fn read_detached_commit(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<CommitId, GitError> {
    const COMMAND: &str = "rev-parse";
    let output = git
        .reading(repository, COMMAND, ["--verify", "HEAD^{commit}"])
        .output()
        .await?;
    parse_commit(COMMAND, String::from_utf8_lossy(&output).trim_end())
}

async fn read_stashes(git: &Git, repository: &RepositoryLayout) -> Result<Vec<Stash>, GitError> {
    const COMMAND: &str = "rev-list";
    let arguments = [
        "--walk-reflogs",
        "--no-commit-header",
        "--format=%H%x00%P%x00%ct%x00%s",
        STASH,
    ];
    let output = git.reading(repository, COMMAND, arguments).output().await?;
    let output = String::from_utf8_lossy(&output);
    output
        .lines()
        .map(|line| {
            let mut fields = line.splitn(4, '\0');
            let mut next = || fields.next().ok_or_else(|| unexpected(COMMAND, line));
            let (commit, parents, created_at, message) = (next()?, next()?, next()?, next()?);
            Ok(Stash {
                commit: parse_commit(COMMAND, commit)?,
                // Il primo genitore è il commit di partenza; gli altri servono solo a git.
                base: parse_commit(COMMAND, parents.split(' ').next().unwrap_or_default())?,
                message: message.to_owned(),
                created_at: parse_time(created_at),
            })
        })
        .collect()
}

fn parse_commit(command: &'static str, text: &str) -> Result<CommitId, GitError> {
    CommitId::parse(text).ok_or_else(|| unexpected(command, text))
}

fn unexpected(command: &'static str, content: &str) -> GitError {
    GitError::InvalidOutput {
        command,
        reason: format!("unexpected answer {content:?}"),
    }
}
