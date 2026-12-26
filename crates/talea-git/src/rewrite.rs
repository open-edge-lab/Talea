//! Risposte dei comandi che riscrivono i file di lavoro.

use crate::error::GitError;
use crate::runner::Answer;

/// Com'è andata una richiesta che riscrive dei file di lavoro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rewrite {
    Done,
    /// Git non ha toccato nulla: queste modifiche locali andrebbero perse.
    Blocked {
        files: Vec<String>,
    },
    /// Alcuni file hanno due versioni fra cui scegliere.
    Conflicts,
}

/// Come comincia l'elenco dei file d'intralcio, qualunque sia il comando.
const IN_THE_WAY: &str = "would be overwritten by";

impl Rewrite {
    /// Il codice di uscita da solo non basta: per lo stesso rifiuto cambia da una versione all'altra, e
    /// `git switch` risponde che è andato tutto bene anche se non è riuscito a sostituire un file.
    pub(crate) fn read(answer: Answer, command: &str) -> Result<Self, GitError> {
        if answer.has_failed_on_a_file() {
            return Err(answer.into_failure(command));
        }
        if answer.exit_code == Some(0) {
            return Ok(Self::Done);
        }
        if answer.stderr.contains(IN_THE_WAY) {
            let files = files_in_the_way(&answer.stderr);
            return Ok(Self::Blocked { files });
        }
        if String::from_utf8_lossy(&answer.stdout).contains("CONFLICT ") {
            return Ok(Self::Conflicts);
        }
        Err(answer.into_failure(command))
    }
}

/// Un nome per riga, rientrato.
fn files_in_the_way(stderr: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut is_list = false;
    for line in stderr.lines() {
        if let Some(name) = line.strip_prefix('\t').filter(|_| is_list) {
            files.push(name.to_owned());
        } else if let Some((_, name)) = line.split_once("Untracked working tree file '") {
            // Di un file nuovo `git reset` scrive solo il primo, tra apici.
            let name = name.split_once("' ").map_or(name, |(name, _)| name);
            files.push(name.to_owned());
        } else {
            is_list = line.contains(IN_THE_WAY);
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::{Rewrite, files_in_the_way};
    use crate::runner::Answer;

    #[test]
    fn files_in_the_way_are_listed() {
        let both = "error: Your local changes to the following files would be overwritten by checkout:\n\ta b.txt\n\tperò\nPlease commit your changes or stash them before you switch branches.\nerror: The following untracked working tree files would be overwritten by checkout:\n\tnew\nPlease move or remove them before you switch branches.\nAborting\n";
        assert_eq!(files_in_the_way(both), ["a b.txt", "però", "new"]);
        let reset = "error: Untracked working tree file 'a b' would be overwritten by merge.\nfatal: Could not reset index file to revision 'x'.";
        assert_eq!(files_in_the_way(reset), ["a b"]);
        // Con delle modifiche in stage alcune versioni scrivono i nomi di seguito, e non si distinguono.
        let staged =
            "Your local changes to the following files would be overwritten by merge:\n  a b c\n";
        assert_eq!(files_in_the_way(staged), [""; 0]);
    }

    #[test]
    fn a_file_that_could_not_be_replaced_is_a_failure() {
        let answer = Answer {
            exit_code: Some(0),
            stdout: Vec::new(),
            stderr: "error: unable to unlink old 'a': Invalid argument\nSwitched to branch 'b'"
                .to_owned(),
        };
        assert!(Rewrite::read(answer, "switch").is_err());
    }
}
