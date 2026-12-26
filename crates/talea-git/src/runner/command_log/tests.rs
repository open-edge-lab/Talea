use std::ffi::OsString;
use std::io;
use std::path::Path;
use std::sync::Arc;

use talea_core::{CommandOutcome, LoggedCommand, RequestId};

use super::{CommandLog, MOST_COMMANDS, Origin, RunningCommand, Starting, on_behalf_of};
use crate::process::ProcessError;

fn start(log: &Arc<CommandLog>, folder: &str, is_change: bool) -> RunningCommand {
    log.start(Starting {
        folder: Path::new(folder),
        command: "merge",
        arguments: &[OsString::from("topic")],
        input: b"",
        is_change,
    })
}

fn outcomes(commands: &[LoggedCommand]) -> Vec<Option<CommandOutcome>> {
    let endings = commands.iter().map(|command| &command.ending);
    endings
        .map(|ending| ending.as_ref().map(|ending| ending.outcome))
        .collect()
}

/// Chi guarda chiede solo le novità: un comando cominciato, poi lo stesso finito.
#[test]
fn only_what_is_new_is_told() {
    let log = Arc::new(CommandLog::default());
    let running = start(&log, "/work", true);
    let first = log.read(Path::new("/work"), 0);
    assert_eq!(outcomes(&first.commands), [None]);
    assert_eq!(first.commands[0].arguments, ["merge", "topic"]);
    let nothing = log.read(Path::new("/work"), first.revision);
    assert_eq!(nothing.commands, Vec::new());

    running.exited(Some(1), "CONFLICT in https://me:secret@example.com");
    let second = log.read(Path::new("/work"), first.revision);
    let [command] = second.commands.as_slice() else {
        panic!("{second:?}");
    };
    assert_eq!(command.id, first.commands[0].id);
    let ending = command.ending.as_ref().unwrap();
    assert_eq!(ending.outcome, CommandOutcome::Exited { code: Some(1) });
    assert_eq!(ending.answer, "CONFLICT in https://***@example.com");
}

#[test]
fn an_abandoned_command_is_not_running_any_more() {
    let log = Arc::new(CommandLog::default());
    drop(start(&log, "/work", false));
    let missing = io::Error::from(io::ErrorKind::NotFound);
    start(&log, "/work", false).failed(&ProcessError::Start(missing));
    start(&log, "/work", true).failed(&ProcessError::Interrupted);
    let commands = log.read(Path::new("/work"), 0).commands;
    let expected = [
        CommandOutcome::Stopped,
        CommandOutcome::NotStarted,
        CommandOutcome::Stopped,
    ];
    assert_eq!(outcomes(&commands), expected.map(Some));
}

/// Le letture sono tante, e non devono far dimenticare le modifiche. Ogni repository vede solo i suoi.
#[test]
fn old_commands_are_forgotten_by_kind() {
    let log = Arc::new(CommandLog::default());
    start(&log, "/work", true).exited(Some(0), "");
    start(&log, "/other", true).exited(Some(0), "");
    for _ in 0..=MOST_COMMANDS {
        start(&log, "/work", false).exited(Some(0), "");
    }
    let commands = log.read(Path::new("/work"), 0).commands;
    assert_eq!(commands.len(), MOST_COMMANDS + 1);
    assert!(commands[0].is_change);
    assert!(commands.is_sorted_by_key(|command| command.id));
    assert_eq!(log.read(Path::new("/other"), 0).commands.len(), 1);
}

#[tokio::test]
async fn commands_know_who_asked_for_them() {
    let log = Arc::new(CommandLog::default());
    let origin = Origin {
        operation: "merge.start",
        request: RequestId::new("a-1".to_owned()),
    };
    on_behalf_of(origin, async { drop(start(&log, "/work", true)) }).await;
    drop(start(&log, "/work", true));
    let commands = log.read(Path::new("/work"), 0).commands;
    let operations = commands.iter().map(|command| command.operation.as_deref());
    assert_eq!(operations.collect::<Vec<_>>(), [Some("merge.start"), None]);
    assert!(commands[0].request.is_some() && commands[1].request.is_none());
}
