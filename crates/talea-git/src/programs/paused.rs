//! Programmi che partirebbero continuando un'operazione in pausa.
//!
//! Di solito l'ha cominciata l'utente. Ma fra i dati di git ce ne può essere una preparata da chi ha creato
//! l'archivio: basterebbe continuarla, o saltare un passo.

use std::collections::BTreeSet;
use std::path::Path;

use talea_core::{Program, ProgramKind, RepositoryLayout};

use crate::error::GitError;
use crate::paused::read;
use crate::runner::Git;
use crate::steps::{OF_REBASE, read_list};

/// Modi di unire due storie che git conosce da sé. Per gli altri avvia `git merge-<nome>`.
const KNOWN_STRATEGIES: &[&str] = &["octopus", "ort", "ours", "recursive", "resolve", "subtree"];

pub async fn read_paused_programs(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<Program>, GitError> {
    let folder = repository.git_dir();
    let mut programs = Vec::new();
    let steps = read_list(folder, OF_REBASE).await?.unwrap_or_default();
    // Di solito è lo stesso dopo ogni commit.
    let commands: BTreeSet<_> = steps.lines().filter_map(command_in).collect();
    let commands = commands.into_iter();
    programs.extend(commands.map(|command| program("rebase", command.to_owned())));
    let strategy = read(folder, "rebase-merge/strategy").await;
    programs.extend(strategy.and_then(|name| unknown_strategy("rebase", &name)));
    let options = folder.join("sequencer/opts");
    if options.symlink_metadata().is_ok() {
        for name in read_strategies(git, repository, &options).await? {
            programs.extend(unknown_strategy("sequencer", &name));
        }
    }
    Ok(programs)
}

/// Comando da eseguire fra un commit e l'altro: `exec npm test`, o `x npm test`.
fn command_in(step: &str) -> Option<&str> {
    let step = step.trim_start_matches([' ', '\t']);
    let (name, command) = step.split_once([' ', '\t', '\r'])?;
    ["exec", "x"].contains(&name).then(|| command.trim())
}

fn unknown_strategy(origin: &str, name: &str) -> Option<Program> {
    let name = name.trim();
    let is_known = name.is_empty() || KNOWN_STRATEGIES.contains(&name);
    (!is_known).then(|| program(origin, format!("git merge-{name}")))
}

/// Le opzioni di una serie di commit sono scritte come una configurazione.
async fn read_strategies(
    git: &Git,
    repository: &RepositoryLayout,
    options: &Path,
) -> Result<Vec<String>, GitError> {
    let arguments = ["--file".into(), options.as_os_str().to_owned()];
    let query = ["-z", "--get-all", "options.strategy"].map(Into::into);
    let reading = git.reading(repository, "config", arguments.into_iter().chain(query));
    let output = match reading.output().await {
        // È la risposta prevista quando non c'è.
        Err(GitError::Failed {
            exit_code: Some(1), ..
        }) => return Ok(Vec::new()),
        output => output?,
    };
    let output = String::from_utf8_lossy(&output);
    Ok(output.split_terminator('\0').map(str::to_owned).collect())
}

fn program(origin: &str, command: String) -> Program {
    Program {
        kind: ProgramKind::Program,
        origin: origin.to_owned(),
        command,
        version: None,
        is_from_repository: true,
    }
}

#[cfg(test)]
mod tests {
    use super::{command_in, unknown_strategy};

    #[test]
    fn only_commands_to_run_are_listed() {
        for (step, command) in [
            ("exec npm test", Some("npm test")),
            ("  x\tsh check.sh ", Some("sh check.sh")),
            ("pick 1a2b3c exec", None),
            ("# exec nothing", None),
            ("break", None),
        ] {
            assert_eq!(command_in(step), command, "{step:?}");
        }
        assert!(unknown_strategy("rebase", "ort\n").is_none());
        let unknown = unknown_strategy("rebase", "anything\n").unwrap();
        assert_eq!(unknown.command, "git merge-anything");
    }
}
