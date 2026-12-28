//! Risposte dei comandi che riscrivono i file di lavoro.

use crate::error::GitError;
use crate::runner::Answer;
use crate::text::without_terminal_codes;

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
    /// Git dice di aver finito, ma un file non si è lasciato sostituire. O forse sì: lo stesso testo può
    /// venire da un hook, e solo lo stato della cartella dice com'è andata.
    Unsure {
        reason: String,
    },
    /// Il branch contiene già tutto.
    Nothing,
    /// Un hook non ha permesso il commit. Ciò che ha scritto di solito spiega perché.
    Refused {
        output: String,
    },
}

/// Come comincia l'elenco dei file d'intralcio, qualunque sia il comando. `git read-tree` scrive solo il primo, sulla
/// stessa riga. Le ultime frasi riguardano una cartella che dovrebbe lasciare il posto a un file, e contiene file che
/// git non conosce.
const IN_THE_WAY: &[&str] = &[
    "would be overwritten by",
    "would be removed by",
    "not uptodate. Cannot merge",
    "would lose untracked files in them",
    "would lose untracked files in it",
];

/// Ciò che precede il nome di un file, fra apici, quando è sulla stessa riga.
const BEFORE_A_NAME: &[&str] = &["Untracked working tree file '", "Entry '", "Updating '"];

/// Un rebase non parte se ci sono modifiche, neppure ai file che non toccherebbe, e non dice quali.
const NOT_CLEAN: &str = "cannot rebase: ";

impl Rewrite {
    /// Il codice di uscita da solo non basta: per lo stesso rifiuto cambia da una versione all'altra, e
    /// `git switch` risponde che è andato tutto bene anche se non è riuscito a sostituire un file.
    pub(crate) fn read(answer: Answer, command: &str) -> Result<Self, GitError> {
        let has_failed = answer.has_failed_on_a_file();
        match answer.exit_code {
            Some(0) if has_failed => {
                let reason = answer.stderr;
                return Ok(Self::Unsure { reason });
            }
            Some(0) => return Ok(Self::Done),
            _ if has_failed => return Err(answer.into_failure(command)),
            _ => {}
        }
        if answer.is_blocked() {
            let files = files_in_the_way(&answer.stderr);
            return Ok(Self::Blocked { files });
        }
        if answer.has_conflicts() {
            return Ok(Self::Conflicts);
        }
        Err(answer.into_author_failure(command))
    }
}

impl Answer {
    /// Vero se git non ha cominciato, per non perdere delle modifiche locali.
    pub(crate) fn is_blocked(&self) -> bool {
        is_about_the_way(&self.stderr) || self.stderr.contains(NOT_CLEAN)
    }

    /// Vero se git non è riuscito e il motivo non è fra quelli previsti: può essere un commit vuoto, un
    /// hook che rifiuta o un errore.
    pub(crate) fn is_unexplained(&self) -> bool {
        self.exit_code != Some(0)
            && !self.has_failed_on_a_file()
            && !self.has_conflicts()
            && !self.is_blocked()
    }

    /// Vero se delle modifiche sono in conflitto.
    pub(crate) fn has_conflicts(&self) -> bool {
        self.exit_code != Some(0) && self.says("CONFLICT ")
    }

    /// Vero se il commit che si voleva creare sarebbe vuoto. Vale solo la risposta di git: fra gli errori
    /// può scrivere qualsiasi cosa anche un hook.
    pub(crate) fn has_nothing_to_commit(&self) -> bool {
        let is_refused = self.exit_code == Some(1);
        is_refused
            && (self.says("nothing to commit")
                || self.says("nothing added")
                || self.says("no changes added"))
    }

    fn says(&self, text: &str) -> bool {
        String::from_utf8_lossy(&self.stdout).contains(text)
    }

    /// Un hook ha scritto perché non va bene.
    pub(crate) fn into_refusal(self) -> Rewrite {
        let output = without_terminal_codes(&self.stderr);
        Rewrite::Refused { output }
    }
}

fn is_about_the_way(line: &str) -> bool {
    IN_THE_WAY.iter().any(|reason| line.contains(reason))
}

/// Un nome per riga, rientrato.
fn files_in_the_way(stderr: &str) -> Vec<String> {
    let mut files = Vec::new();
    let mut is_list = false;
    for line in stderr.lines() {
        if let Some(name) = line.strip_prefix('\t').filter(|_| is_list) {
            files.push(name.to_owned());
        } else {
            is_list = is_about_the_way(line);
            let mut after = BEFORE_A_NAME
                .iter()
                .filter_map(|before| line.split_once(before));
            if let Some((_, name)) = after.next().filter(|_| is_list) {
                let name = name.rsplit_once("' ").map_or(name, |(name, _)| name);
                files.push(name.to_owned());
            }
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
        for reason in [
            "Entry 'it's here' not uptodate. Cannot merge.",
            "Entry 'it's here' would be overwritten by merge. Cannot merge.",
            "Updating 'it's here' would lose untracked files in it",
            "Untracked working tree file 'it's here' would be removed by merge.",
        ] {
            assert_eq!(files_in_the_way(&format!("error: {reason}")), ["it's here"]);
        }
        // Con delle modifiche in stage alcune versioni scrivono i nomi di seguito, e non si distinguono.
        let staged =
            "Your local changes to the following files would be overwritten by merge:\n  a b c\n";
        assert_eq!(files_in_the_way(staged), [""; 0]);
    }

    #[test]
    fn a_file_that_could_not_be_replaced_is_never_a_success() {
        let stderr = "error: unable to unlink old 'a': Invalid argument\nSwitched to branch 'b'";
        let answer = |exit_code| Answer {
            exit_code: Some(exit_code),
            stdout: Vec::new(),
            stderr: stderr.to_owned(),
        };
        let reason = stderr.to_owned();
        assert_eq!(
            Rewrite::read(answer(0), "switch").unwrap(),
            Rewrite::Unsure { reason }
        );
        assert!(Rewrite::read(answer(1), "switch").is_err());
    }
}
