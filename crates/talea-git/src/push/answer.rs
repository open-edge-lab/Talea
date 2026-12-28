//! Com'è andato un invio, secondo ciò che ne scrive git.

use crate::error::GitError;
use crate::network_failure::network_failure;
use crate::runner::Answer;
use crate::text::without_terminal_codes;

/// Che cosa ha risposto il remoto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushAnswer {
    Sent(Sent),
    /// Nel remoto c'era già tutto.
    UpToDate,
    /// Nel remoto c'è qualcosa che si perderebbe: altri commit, o un tag diverso con lo stesso nome.
    Behind,
    /// Il remoto non è più com'era quando l'utente ha deciso.
    Changed,
    /// Il server non lo permette, per esempio perché il branch è protetto.
    Rejected {
        output: String,
    },
    /// Un hook di questo repository ha fermato tutto prima di inviare.
    Refused {
        output: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// Manca se nel remoto il branch non c'era, o se è stato sostituito.
    pub commits: Option<u64>,
    /// Tag arrivati insieme ai commit.
    pub tags: usize,
}

/// Riga dedicata a un branch o a un tag, come ` <TAB>refs/heads/main:refs/heads/main<TAB>558eba5..112a9d3`.
#[derive(Debug)]
pub(super) struct Line {
    flag: char,
    target: String,
    summary: String,
}

impl Line {
    fn parse(line: &str) -> Option<Self> {
        let mut fields = line.split('\t');
        let (flag, names, summary) = (fields.next()?, fields.next()?, fields.next()?);
        let mut flag = flag.chars();
        let (Some(flag), None) = (flag.next(), flag.next()) else {
            return None;
        };
        let (_, target) = names.rsplit_once(':')?;
        Some(Self {
            flag,
            target: target.to_owned(),
            summary: summary.to_owned(),
        })
    }

    fn is_refused(&self) -> bool {
        self.flag == '!'
    }
}

/// Ciò che git racconta di un invio.
#[derive(Debug)]
pub(super) enum Report {
    /// Il remoto ha risposto.
    Answered {
        own: Line,
        others: Vec<Line>,
        /// Ciò che ha scritto il server.
        said: String,
    },
    Refused {
        output: String,
    },
}

impl Report {
    /// `target` è il nome completo di ciò che si voleva cambiare.
    pub(super) fn parse(answer: Answer, target: &str) -> Result<Self, GitError> {
        let output = String::from_utf8_lossy(&answer.stdout);
        // Un hook può averci scritto altro.
        let lines = output.lines().filter_map(Line::parse);
        let (mut own, others): (Vec<_>, Vec<_>) = lines.partition(|line| line.target == target);
        // Un remoto può avere più indirizzi: basta che uno non abbia voluto.
        let refused = own.iter().position(Line::is_refused);
        let own = match refused {
            Some(refused) => own.swap_remove(refused),
            None => match own.pop() {
                Some(own) => own,
                None => return refused_or_failed(answer),
            },
        };
        let is_answer = [' ', '+', '-', '*', '='].contains(&own.flag);
        let is_refusal = own.is_refused() && !own.summary.starts_with("[remote failure]");
        if !is_answer && !is_refusal {
            // La connessione è caduta prima della risposta: non si sa com'è andata.
            let reason = answer.stderr;
            return Err(GitError::Unreachable { reason });
        }
        let said = said_by_server(&answer.stderr);
        Ok(Self::Answered { own, others, said })
    }

    /// Commit inviati, come `558eba5..112a9d3`, se il branch è solo avanzato.
    ///
    /// Quella riga la compone git, ma il server può metterci del suo: se non è fatta proprio così, per un altro comando
    /// potrebbe essere un'opzione.
    pub(super) fn advanced(&self) -> Option<&str> {
        let is_object = |name: &str| {
            (4..=64).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_hexdigit())
        };
        let is_range = |range: &str| {
            let ends = range.split_once("..");
            ends.is_some_and(|(from, to)| is_object(from) && is_object(to))
        };
        match self {
            Self::Answered { own, .. } if own.flag == ' ' && is_range(&own.summary) => {
                Some(&own.summary)
            }
            _ => None,
        }
    }

    pub(super) fn into_answer(self, commits: Option<u64>) -> PushAnswer {
        let (own, others, said) = match self {
            Self::Answered { own, others, said } => (own, others, said),
            Self::Refused { output } => return PushAnswer::Refused { output },
        };
        let has_reason = |reason: &str| own.summary.contains(reason);
        if own.is_refused() && has_reason("(stale info)") {
            return PushAnswer::Changed;
        }
        if own.is_refused() && own.summary.starts_with("[rejected]") {
            return PushAnswer::Behind;
        }
        let all: Vec<_> = [own].into_iter().chain(others).collect();
        let refused: Vec<_> = all.iter().filter(|line| line.is_refused()).collect();
        if !refused.is_empty() {
            let reasons = refused.iter().map(|line| {
                let Line {
                    target, summary, ..
                } = line;
                format!("{target}: {summary}")
            });
            let output = reasons.collect::<Vec<_>>().join("\n");
            let parts = [said, output].into_iter().filter(|part| !part.is_empty());
            let output = parts.collect::<Vec<_>>().join("\n");
            return PushAnswer::Rejected { output };
        }
        let tags = all.iter().skip(1).filter(|line| line.flag == '*').count();
        match all.first() {
            Some(own) if own.flag == '=' && tags == 0 => PushAnswer::UpToDate,
            Some(own) if own.flag == '=' => PushAnswer::Sent(Sent {
                commits: Some(0),
                tags,
            }),
            _ => PushAnswer::Sent(Sent { commits, tags }),
        }
    }
}

/// Git non è arrivato a proporre nulla al remoto: non l'ha raggiunto, o un hook non ha voluto.
fn refused_or_failed(answer: Answer) -> Result<Report, GitError> {
    let output = answer.everything_said();
    if answer.stderr.contains("does not match any") {
        // Il branch o il tag da inviare nel frattempo è stato eliminato.
        let reason = answer.stderr;
        return Err(GitError::Outdated { reason });
    }
    match network_failure(answer, super::COMMAND) {
        GitError::Failed {
            exit_code: Some(1), ..
        } => {
            // L'ultima riga la aggiunge git, e non dice nulla di più.
            let lines = output.lines();
            let lines =
                lines.filter(|line| !line.starts_with("error: failed to push some refs to"));
            let output = lines.collect::<Vec<_>>().join("\n");
            Ok(Report::Refused {
                output: without_terminal_codes(&output),
            })
        }
        failure => Err(failure),
    }
}

/// Righe scritte dal server, che git distingue dalle sue.
fn said_by_server(stderr: &str) -> String {
    let lines = stderr.lines().filter_map(|line| {
        let line = line.strip_prefix("remote:")?;
        Some(line.strip_prefix(' ').unwrap_or(line).trim_end())
    });
    let lines = lines.collect::<Vec<_>>().join("\n");
    without_terminal_codes(lines.trim())
}

#[cfg(test)]
mod tests {
    use super::{PushAnswer, Report, Sent};
    use crate::error::GitError;
    use crate::runner::Answer;

    const MAIN: &str = "refs/heads/main";

    fn report(exit_code: i32, stdout: &str, stderr: &str) -> Result<Report, GitError> {
        let answer = Answer {
            exit_code: Some(exit_code),
            stdout: stdout.as_bytes().to_vec(),
            stderr: stderr.to_owned(),
        };
        Report::parse(answer, MAIN)
    }

    fn told(line: &str, stderr: &str) -> PushAnswer {
        let stdout = format!("To https://a.b/c\n{line}\nDone\n");
        report(1, &stdout, stderr).unwrap().into_answer(Some(2))
    }

    #[test]
    fn answers_are_told_apart() {
        let sent = |commits, tags| PushAnswer::Sent(Sent { commits, tags });
        let names = "refs/heads/main:refs/heads/main";
        for (line, expected) in [
            (format!(" \t{names}\t558eba5..112a9d3"), sent(Some(2), 0)),
            (
                format!(" \t{names}\t558eba5..112a9d3\n*\trefs/tags/v1:refs/tags/v1\t[new tag]"),
                sent(Some(2), 1),
            ),
            (format!("=\t{names}\t[up to date]"), PushAnswer::UpToDate),
            (
                format!("=\t{names}\t[up to date]\n*\trefs/tags/v1:refs/tags/v1\t[new tag]"),
                sent(Some(0), 1),
            ),
            (
                format!("!\t{names}\t[rejected] (fetch first)"),
                PushAnswer::Behind,
            ),
            (
                format!("!\t{names}\t[rejected] (non-fast-forward)"),
                PushAnswer::Behind,
            ),
            (
                "!\t(delete):refs/heads/main\t[rejected] (stale info)".to_owned(),
                PushAnswer::Changed,
            ),
        ] {
            assert_eq!(told(&line, ""), expected, "{line}");
        }
        let main = report(0, &format!(" \t{names}\t558eba5..112a9d3"), "").unwrap();
        assert_eq!(main.advanced(), Some("558eba5..112a9d3"));
        // Un server può mettere del suo in questa riga, che poi indica dei commit a un altro comando.
        for (flag, summary) in [
            ("+", "558eba5...112a9d3 (forced update)"),
            (" ", "--output=victim.txt"),
            (" ", "558eba5..--output=victim.txt"),
            (" ", "558eba5..112a9d3 --all"),
            (" ", ".."),
        ] {
            let main = report(0, &format!("{flag}\t{names}\t{summary}"), "").unwrap();
            assert_eq!(main.advanced(), None, "{summary}");
        }
    }

    /// Spiega più il server che git.
    #[test]
    fn the_server_explains_why_it_does_not_want() {
        let line =
            "!\trefs/heads/main:refs/heads/main\t[remote rejected] (pre-receive hook declined)";
        let stderr = "remote: error: GH006: Protected branch update failed.        \nremote: \nerror: failed to push";
        let expected = "error: GH006: Protected branch update failed.\n\
            refs/heads/main: [remote rejected] (pre-receive hook declined)";
        let output = expected.to_owned();
        assert_eq!(told(line, stderr), PushAnswer::Rejected { output });
        // I commit sono arrivati, un loro tag no: bisogna saperlo.
        let lines = " \trefs/heads/main:refs/heads/main\t558eba5..112a9d3\n\
            !\trefs/tags/v1:refs/tags/v1\t[remote rejected] (hook declined)";
        let output = "refs/tags/v1: [remote rejected] (hook declined)".to_owned();
        assert_eq!(told(lines, ""), PushAnswer::Rejected { output });
    }

    #[test]
    fn a_hook_that_refuses_is_not_a_failure_of_the_network() {
        let stderr = "2 tests failed\nerror: failed to push some refs to 'https://a.b/c'";
        let refused = report(1, "running the tests", stderr).unwrap();
        let output = "running the tests\n2 tests failed".to_owned();
        assert_eq!(refused.into_answer(None), PushAnswer::Refused { output });

        let stderr =
            "error: RPC failed; curl 56\nerror: failed to push some refs to 'https://a.b/c'";
        let unreachable = report(1, "", stderr).unwrap_err();
        assert!(matches!(unreachable, GitError::Unreachable { .. }));
        for line in [
            "!\ta:refs/heads/main\t[remote failure] (x)",
            "X\ta:refs/heads/main\t[no match]",
        ] {
            let unknown = report(1, line, "").unwrap_err();
            assert!(matches!(unknown, GitError::Unreachable { .. }), "{line}");
        }
        assert!(matches!(
            report(128, "", "fatal: no"),
            Err(GitError::Failed { .. })
        ));
    }
}
