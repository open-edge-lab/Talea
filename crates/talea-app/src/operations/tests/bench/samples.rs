//! Repository di partenza, e risposte che si ripetono in molte prove.

use serde_json::{Value, json};
use talea_testkit::TestRepository;

/// `topic` cambia la prima riga di `shared.txt` e aggiunge `topic.txt`. Si comincia da `main`.
pub fn with_topic() -> TestRepository {
    let test = TestRepository::with_commit();
    test.write("shared.txt", "a\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Second");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "TOPIC\nb\nc\nd\ne\nf\ng\nh\n");
    test.write("topic.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test
}

/// Come [`with_topic`], ma anche `main` è andato avanti, senza toccare gli stessi file.
pub fn with_two_stories() -> TestRepository {
    let test = with_topic();
    test.write("main.txt", "main\n");
    test.commit("Main");
    test
}

/// Come [`with_topic`], ma anche `main` ha cambiato la prima riga di `shared.txt`.
pub fn with_conflict() -> TestRepository {
    let test = with_topic();
    test.write("shared.txt", "MAIN\nb\nc\nd\ne\nf\ng\nh\n");
    test.commit("Main");
    test
}

/// Richiesta di unire `topic`.
pub fn merge_topic(local_changes: &str) -> Value {
    json!({ "branch": { "kind": "local", "name": "topic" }, "localChanges": local_changes })
}

/// Scelta di una versione per `shared.txt`.
pub fn side(side: &str) -> Value {
    json!({ "path": "shared.txt", "side": side })
}

/// Risposta di un'operazione riuscita.
pub fn done(is_work_stashed: bool) -> Value {
    json!({
        "kind": "done",
        "isWorkStashed": is_work_stashed,
        "strayCommits": 0,
        "keptInTrash": [],
    })
}

/// Risposta di un'operazione abbandonata.
pub fn abandoned(is_work_stashed: bool) -> Value {
    json!({
        "kind": "done",
        "isWorkStashed": is_work_stashed,
        "isBranchBack": true,
        "strayCommits": 0,
        "areChoicesStashed": false,
        "filesLeftBehind": [],
        "keptInTrash": [],
    })
}

/// Come [`abandoned`], ma ciò che si era scritto nei file in conflitto è in uno stash.
pub fn abandoned_with_choices(is_work_stashed: bool) -> Value {
    let mut outcome = abandoned(is_work_stashed);
    outcome["areChoicesStashed"] = json!(true);
    outcome
}

pub fn conflicts() -> Value {
    json!({ "kind": "conflicts" })
}

pub fn blocked(files: &[&str]) -> Value {
    json!({ "kind": "blocked", "files": files })
}

/// Richiesta di ripartire da `topic`.
pub fn rebase_topic(local_changes: &str) -> Value {
    json!({ "onto": { "kind": "local", "name": "topic" }, "localChanges": local_changes })
}
