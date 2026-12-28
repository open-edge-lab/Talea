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
    let line = "!\trefs/heads/main:refs/heads/main\t[remote rejected] (pre-receive hook declined)";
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

    let stderr = "error: RPC failed; curl 56\nerror: failed to push some refs to 'https://a.b/c'";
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
