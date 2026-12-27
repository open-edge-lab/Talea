//! L'editor salva un file proprio mentre Talea lo toglie di mezzo: per metterlo da parte, o perché l'utente lo ha scartato.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::TestRepository;

use super::bench::{Bench, merge_topic as merge, with_two_stories};
use super::meanwhile::WRITTEN;

const MINE: &str = "a\nb\nc\nd\ne\nf\ng\nMINE\n";

/// Un file che l'unione di `topic` cambierebbe, e uno che non c'entra.
fn with_changes() -> TestRepository {
    let test = with_two_stories();
    test.write("shared.txt", MINE);
    test.write("README.md", "mine\n");
    test
}

/// Salva `shared.txt`, una volta sola. Git ne conosce già il contenuto, come se lo si fosse anche messo in stage.
fn save() -> String {
    let text = WRITTEN.trim();
    format!(
        "[ -e ../once ] || {{ touch ../once; echo '{text}' >shared.txt; \
         git hash-object -w shared.txt >/dev/null; }}"
    )
}

/// La versione nuova è arrivata prima che il file se ne andasse: non è cambiato nulla.
#[tokio::test]
async fn a_file_saved_just_before_leaving_stays() {
    let operations = [
        ("merge.start", merge("put_aside")),
        ("stash.push", json!({ "message": null })),
        ("discard.all", json!({})),
    ];
    for (operation, input) in operations {
        let bench = Bench::new(with_changes()).await;
        // Lo stage cambia un attimo prima dei file.
        bench.user_hook("post-index-change", &save());
        let subjects = bench.subjects();
        let refused = bench.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::FilesChanged), "{operation}");
        assert_eq!(bench.text("shared.txt").as_deref(), Some(WRITTEN));
        assert_eq!(bench.text("README.md").as_deref(), Some("mine\n"));
        let status = bench.test.git(&["status", "--porcelain"]);
        assert_eq!(status, " M README.md\n M shared.txt", "{operation}");
        assert_eq!(bench.subjects(), subjects, "{operation}");
        assert_eq!(bench.stashes(), 0, "{operation}");
        assert_eq!(bench.trashed(), "", "{operation}");
    }
}

/// `shared.txt` ha un filtro che lo salva proprio mentre git lo sta riscrivendo.
async fn saved_by_a_filter() -> Bench {
    let test = with_two_stories();
    test.write(".gitattributes", "shared.txt filter=saving\n");
    test.commit("Attributes");
    test.write("shared.txt", MINE);
    test.write("README.md", "mine\n");
    let bench = Bench::new(test).await;
    let global = bench.test.global_config();
    let global = global.to_str().unwrap();
    let smudge = format!("{}; cat", save());
    for (name, value) in [("smudge", smudge.as_str()), ("clean", "cat")] {
        let name = format!("filter.saving.{name}");
        bench.test.git(&["config", "--file", global, &name, value]);
    }
    bench
}

/// La versione nuova arriva quando il file non c'è già più: restano entrambe, una nella cartella e una nello stash.
#[tokio::test]
async fn a_file_saved_just_after_leaving_stays() {
    for operation in ["merge.start", "stash.push"] {
        let bench = saved_by_a_filter().await;
        let input = match operation {
            "merge.start" => merge("put_aside"),
            _ => json!({ "message": null }),
        };
        let subjects = bench.subjects();
        let refused = bench.try_call(operation, input).await;
        assert_eq!(refused, Err(ErrorCode::LocalChangesStashed), "{operation}");
        assert_eq!(bench.text("shared.txt").as_deref(), Some(WRITTEN));
        assert_eq!(bench.text("README.md").as_deref(), Some("mine\n"));
        assert_eq!(bench.subjects(), subjects, "{operation}");
        assert_eq!(bench.stashes(), 1, "{operation}");
        let kept = bench.test.git(&["show", "stash@{0}:shared.txt"]) + "\n";
        assert_eq!(kept, MINE, "{operation}");
    }
}

/// Scartando dei file, quello appena salvato non è fra le modifiche a cui l'utente ha rinunciato. E gli altri tornano: con
/// una versione in stage e un'altra nella cartella, tutte e due.
#[tokio::test]
async fn a_file_saved_while_it_is_discarded_stays() {
    let bench = saved_by_a_filter().await;
    bench.test.git(&["add", "README.md"]);
    bench.test.write("README.md", "mine, twice\n");
    let input = json!({ "files": ["README.md", "shared.txt"] });
    bench.try_call("discard.files", input).await.unwrap_err();
    assert_eq!(bench.text("shared.txt").as_deref(), Some(WRITTEN));
    assert_eq!(bench.text("README.md").as_deref(), Some("mine, twice\n"));
    assert_eq!(bench.test.git(&["show", ":README.md"]), "mine");
}
