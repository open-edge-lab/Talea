//! File che git ha scritto prima di fermarsi a metà, e che sembrano dell'utente.

use std::collections::BTreeMap;

use talea_core::{CommitId, RepositoryLayout, RepositoryPath};

use crate::error::GitError;
use crate::object_id::ObjectId;
use crate::runner::{ChangingGit, Git};
use crate::steps::{OF_REBASE, OF_SERIES, read_list};
use crate::work_file::WorkFile;

/// Commit che un'operazione in pausa stava applicando, o sta per riprovare.
pub async fn read_incoming(git: &Git, repository: &RepositoryLayout) -> Option<CommitId> {
    let mut named = Vec::new();
    for todo in [OF_REBASE, OF_SERIES] {
        let todo = read_list(repository.git_dir(), todo).await;
        let todo = todo.ok().flatten().unwrap_or_default();
        let picks = todo.lines().filter_map(|line| {
            let mut words = line.split_whitespace();
            let command = words.next()?;
            let commit = words.next()?;
            let is_commit = commit.bytes().all(|byte| byte.is_ascii_hexdigit());
            (is_commit && !matches!(command, "exec" | "x")).then(|| commit.to_owned())
        });
        named.extend(picks.take(1));
    }
    let special = ["CHERRY_PICK_HEAD", "REBASE_HEAD"].map(str::to_owned);
    for name in named.into_iter().chain(special) {
        let commit = format!("{name}^{{commit}}");
        let reading = git.reading(repository, "rev-parse", ["--verify", "--quiet", &commit]);
        let Ok(output) = reading.output().await else {
            continue;
        };
        if let Some(commit) = CommitId::parse(String::from_utf8_lossy(&output).trim_end()) {
            return Some(commit);
        }
    }
    None
}

/// Fra i file indicati, quelli che contengono proprio ciò che un commit registra per loro. Il commit si può
/// indicare anche con il nome completo di un riferimento.
pub async fn written_from(
    git: &ChangingGit,
    repository: &RepositoryLayout,
    commit: &str,
    files: Vec<RepositoryPath>,
) -> Result<Vec<RepositoryPath>, GitError> {
    const LIST: &str = "ls-tree";
    const HASH: &str = "hash-object";
    // Un nome con un a capo non si può chiedere: resta dov'è.
    let is_askable = |path: &RepositoryPath| {
        let found = WorkFile::find(repository.root(), path);
        matches!(found, WorkFile::File { .. }) && !path.as_str().contains(['\n', '\r', '"'])
    };
    let files: Vec<_> = files.into_iter().filter(is_askable).collect();
    if files.is_empty() {
        return Ok(files);
    }
    let names: Vec<_> = files.iter().map(RepositoryPath::as_str).collect();
    let arguments = ["-r", "-z", commit, "--"].into_iter();
    let arguments = arguments.chain(names.iter().copied().filter(|_| names.len() <= 100));
    let output = git.reader().reading(repository, LIST, arguments);
    let output = output.output().await?;
    let output = String::from_utf8_lossy(&output);
    // Per ogni file `<modo> <tipo> <oggetto>`, un tab e il nome.
    let registered: BTreeMap<_, _> = output
        .split_terminator('\0')
        .filter_map(|line| {
            let (description, name) = line.split_once('\t')?;
            Some((name, ObjectId::parse(description.rsplit(' ').next()?)?))
        })
        .collect();
    // Con i filtri, come quando si mette in stage: su Windows possono cambiare anche i fine riga.
    let change = git.change(repository, HASH, ["--stdin-paths"]);
    let output = change.about(names.join("\n").into_bytes()).run().await?;
    let output = String::from_utf8_lossy(&output);
    let contents: Vec<_> = output.lines().map(ObjectId::parse).collect();
    let written = files.into_iter().zip(contents).filter(|(path, content)| {
        let known = registered.get(path.as_str());
        known.is_some() && known == content.as_ref()
    });
    Ok(written.map(|(path, _)| path).collect())
}
