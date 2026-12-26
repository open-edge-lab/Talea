//! Comandi mostrati a chi vuole sapere che cosa fa Talea.

use serde_json::{Value, json};

use super::bench::{Bench, conflicts, merge_topic as merge, with_conflict, with_topic};
use super::meanwhile::WAIT;

async fn read(bench: &Bench, after: &Value) -> (Value, Vec<Value>) {
    let news = bench.call("commands.read", json!({ "after": after })).await;
    let commands = news["commands"].as_array().unwrap().clone();
    (news["revision"].clone(), commands)
}

fn is_named(command: &Value, name: &str) -> bool {
    command["arguments"][0] == name
}

/// Un'azione, i suoi comandi e com'è andata.
#[tokio::test]
async fn a_merge_shows_its_commands() {
    let bench = Bench::new(with_conflict()).await;
    let (before, _) = read(&bench, &json!(0)).await;
    assert_eq!(bench.call("merge.start", merge("keep")).await, conflicts());
    let (after, commands) = read(&bench, &before).await;
    let of_merge = |command: &&Value| command["operation"] == "merge.start";
    let mine: Vec<_> = commands.iter().filter(of_merge).collect();
    assert!(mine.len() > 1);
    assert!(mine.iter().all(|it| it["request"] == mine[0]["request"]));
    let changes = mine.iter().filter(|command| command["isChange"] == true);
    let merged: Vec<_> = changes.filter(|it| is_named(it, "merge")).collect();
    let [merged] = merged.as_slice() else {
        panic!("{merged:?}");
    };
    let arguments = merged["arguments"].as_array().unwrap();
    assert!(
        arguments
            .iter()
            .any(|it| it.as_str().unwrap().contains("topic"))
    );
    assert_eq!(
        merged["ending"]["outcome"],
        json!({ "kind": "exited", "code": 1 })
    );
    let answer = merged["ending"]["answer"].as_str().unwrap();
    assert!(answer.contains("CONFLICT") && answer.contains("shared.txt"));
    assert_eq!(read(&bench, &after).await.1, Vec::<Value>::new());
}

/// Di uno scarto si vedono i file, che git riceve a parte.
#[tokio::test]
async fn files_are_shown_with_their_command() {
    let test = with_topic();
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let files = json!({ "files": ["README.md"] });
    bench.call("discard.files", files).await;
    let (_, commands) = read(&bench, &json!(0)).await;
    let restored = commands.iter().find(|it| is_named(it, "restore")).unwrap();
    assert_eq!(restored["files"], json!(["README.md"]));
    assert_eq!(restored["fileCount"], 1);
    let arguments = restored["arguments"].to_string();
    assert!(!arguments.contains("pathspec"), "{arguments}");
}

/// Un hook può durare minuti: il comando si vede già mentre lavora.
#[tokio::test]
async fn a_running_command_is_shown() {
    let bench = Bench::new(with_topic()).await;
    bench.test.write("mine.txt", "mine\n");
    bench.user_hook("pre-commit", WAIT);
    let input = json!({ "message": "Mine", "files": ["mine.txt"] });
    // Durante l'hook il turno è del commit, e questa lettura non lo aspetta.
    let look = async {
        bench.test.wait_for("running").await;
        let (_, commands) = read(&bench, &json!(0)).await;
        std::fs::write(bench.test.parent().join("written"), "").unwrap();
        commands.into_iter().rfind(|it| is_named(it, "commit"))
    };
    let (created, running) = tokio::join!(bench.call("commit.create", input), look);
    assert_eq!(created["kind"], "created");
    let running = running.unwrap();
    assert_eq!(running["ending"], Value::Null);
    let (_, commands) = read(&bench, &json!(0)).await;
    let ended = commands
        .iter()
        .find(|it| it["id"] == running["id"])
        .unwrap();
    assert_eq!(ended["ending"]["outcome"]["code"], 0);
}
