//! Lettura di branch, tag, modifiche messe da parte e cartelle di lavoro.

use std::path::{Path, PathBuf};

use talea_core::{
    CommitId, Head, LinkedWorkTree, LocalBranch, References, RemoteBranch, RepositoryLayout, Stash,
    Tag,
};

use crate::error::GitError;
use crate::runner::Git;
use crate::text::parse_time;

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
    let (list, work_trees) = tokio::try_join!(list.output(), read_work_trees(git, repository))?;
    let mut references = Listed::default();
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
            .and_then(|name| name.split_once('/'))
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

/// Cartelle di lavoro dello stesso repository. L'elenco è vuoto se quella aperta è l'unica.
async fn read_work_trees(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<LinkedWorkTree>, GitError> {
    const COMMAND: &str = "worktree";
    // Quasi sempre non ce ne sono altre, e allora non serve chiederlo a git.
    let linked = repository.common_dir().join("worktrees");
    if !tokio::fs::try_exists(linked).await.unwrap_or(true) {
        return Ok(Vec::new());
    }
    let output = git
        .reading(repository, COMMAND, ["list", "--porcelain", "-z"])
        .output()
        .await?;
    let output = String::from_utf8_lossy(&output);
    let current = same_form(repository.root()).await;
    let mut work_trees = Vec::new();
    // Ogni cartella è un gruppo di righe chiuse da uno zero; i gruppi sono separati da un altro.
    for group in output.split("\0\0").filter(|group| !group.is_empty()) {
        let value = |name: &str| {
            let mut lines = group.split('\0');
            lines.find_map(|line| line.strip_prefix(name))
        };
        let path = value("worktree ").ok_or_else(|| unexpected(COMMAND, group))?;
        let path: PathBuf = Path::new(path).components().collect();
        work_trees.push(LinkedWorkTree {
            is_current: same_form(&path).await == current,
            path,
            branch: value("branch ").and_then(short_name),
            // Un branch senza commit ha un identificatore di soli zeri.
            commit: value("HEAD ")
                .filter(|commit| commit.bytes().any(|byte| byte != b'0'))
                .and_then(CommitId::parse),
        });
    }
    if let [_only] = work_trees.as_slice() {
        work_trees.clear();
    }
    Ok(work_trees)
}

/// Percorso confrontabile con un altro, anche se uno dei due passa da un collegamento.
async fn same_form(path: &Path) -> PathBuf {
    // Una cartella collegata può essere stata eliminata: allora vale il percorso com'è scritto.
    tokio::fs::canonicalize(path)
        .await
        .unwrap_or_else(|_| path.to_owned())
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
