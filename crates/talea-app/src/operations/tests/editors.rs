//! Editor esterno per i file in conflitto.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::bench::{Bench, merge_topic, side, with_conflict};

/// Comando che annota quale file gli viene chiesto di aprire.
fn note_taker(bench: &Bench) -> String {
    let note = bench.test.parent().join("opened");
    let note = note.to_string_lossy().replace('\\', "/");
    format!("sh -c 'printf %s \"$1\" > \"{note}\"' --")
}

fn set_editor(bench: &Bench, scope: &str, editor: &str) {
    let global = bench.test.global_config();
    let place = match scope {
        "global" => global.to_str().unwrap(),
        _ => ".git/config",
    };
    bench
        .test
        .git(&["config", "--file", place, "core.editor", editor]);
}

/// Quello indicato dal repository lo ha scelto chi lo ha scritto, non l'utente.
#[tokio::test]
async fn only_the_editor_of_the_user_is_started() {
    let bench = Bench::new(with_conflict()).await;
    bench.call("merge.start", merge_topic("keep")).await;
    let path = json!({ "path": "shared.txt" });
    set_editor(&bench, "local", &note_taker(&bench));
    let unknown = bench.try_call("conflict.open_editor", path.clone()).await;
    assert_eq!(unknown, Err(ErrorCode::EditorUnknown));
    set_editor(&bench, "global", "vim");
    let unknown = bench.try_call("conflict.open_editor", path.clone()).await;
    assert_eq!(unknown, Err(ErrorCode::EditorUnknown));
    assert!(!bench.test.parent().join("opened").exists());

    set_editor(&bench, "global", &note_taker(&bench));
    bench.call("conflict.open_editor", path.clone()).await;
    bench.test.wait_for("opened").await;
    let opened = std::fs::read_to_string(bench.test.parent().join("opened")).unwrap();
    assert!(opened.replace('\\', "/").ends_with("repository/shared.txt"));

    // Un file già risolto torna con tutte e due le versioni.
    bench.call("conflict.choose", side("ours")).await;
    bench.call("conflict.open_editor", path.clone()).await;
    let status = bench.status().await;
    assert_eq!(status["conflicted"][0]["path"], "shared.txt");
    set_editor(&bench, "global", "no-such-editor-anywhere");
    // Su un computer sovraccarico la shell può rispondere dopo che Talea ha smesso di aspettarla.
    let mut attempts = 0;
    while bench.try_call("conflict.open_editor", path.clone()).await
        != Err(ErrorCode::EditorNotStarted)
    {
        attempts += 1;
        assert!(attempts < 5, "a missing editor was started");
    }
}

/// Si sceglie solo fra quelli trovati sul PC.
#[tokio::test]
async fn an_editor_is_chosen_among_those_installed() {
    let bench = Bench::new(with_conflict()).await;
    let list = async || bench.call_general("editor.list", json!({})).await;
    assert_eq!(list().await, Ok(json!([])));
    let place = if cfg!(windows) {
        "programs/Zed/Zed.exe"
    } else if cfg!(target_os = "macos") {
        "programs/Zed.app"
    } else {
        "programs/zed"
    };
    let place = bench.test.parent().join(place);
    std::fs::create_dir_all(place.parent().unwrap()).unwrap();
    std::fs::write(&place, "").unwrap();
    let zed = json!([{ "id": "zed", "name": "Zed" }]);
    assert_eq!(list().await, Ok(zed));
    let invalid = json!({ "editor": "calc.exe" });
    let refused = bench.call_general("editor.choose", invalid).await;
    assert_eq!(refused, Err(ErrorCode::OperationInputInvalid));

    bench.call("merge.start", merge_topic("keep")).await;
    let path = json!({ "path": "shared.txt" });
    let editor = json!({ "editor": "zed" });
    let chosen = bench.call_general("editor.choose", editor).await;
    assert_eq!(chosen, Ok(Value::Null));
    // Trovato ma non avviabile: è un file vuoto.
    let refused = bench.try_call("conflict.open_editor", path).await;
    assert_eq!(refused, Err(ErrorCode::EditorNotStarted));
}
