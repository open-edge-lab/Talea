//! Un file che si smette di registrare e si comincia a ignorare, come `.env`, prima di averlo detto in un commit: sul
//! disco c'è ancora, con ciò che contiene, ma lo stato mostra solo la sua eliminazione.

use serde_json::json;
use talea_testkit::TestRepository;

use super::{Team, lines, undo};
use crate::operations::tests::bench::Bench;

const NAME: &str = "local.env";

async fn team() -> Team {
    let test = TestRepository::with_commit();
    for name in [NAME, "shared.txt"] {
        test.write(name, &lines(&[]));
    }
    test.commit("Second");
    Team::sharing(test).await
}

/// Ciò che contiene non è in nessun commit, e nessuno stash lo registra.
fn stop_registering(bench: &Bench) {
    bench.test.git(&["rm", "--quiet", "--cached", NAME]);
    bench.test.write(".gitignore", "*.env\n");
    bench.test.git(&["add", ".gitignore"]);
    bench.test.write(NAME, "SECRET\n");
}

/// Se l'ha cambiato anche il collega sono due versioni fra cui scegliere, come per ogni altro file.
#[tokio::test]
async fn a_pull_keeps_what_it_contains() {
    for way in ["merge", "rebase"] {
        for (name, kind) in [("shared.txt", "done"), (NAME, "conflicts")] {
            let case = format!("{way}, {name} arrives");
            let team = team().await;
            let bench = &team.bench;
            team.colleague_sends(name, &lines(&[(11, "THEIRS")]));
            stop_registering(bench);
            team.fetch().await;
            let before = bench.picture();
            assert_eq!(team.pull(way).await["kind"], kind, "{case}");
            let text = bench.text(NAME).unwrap();
            assert!(text.contains("SECRET\n"), "{case}: {text}");
            if kind == "done" {
                undo(bench).await;
            } else {
                bench.call("paused.abort", json!({})).await;
            }
            assert_eq!(bench.picture(), before, "{case}");
        }
    }
}

#[tokio::test]
async fn a_stash_gives_it_back() {
    let team = team().await;
    let bench = &team.bench;
    stop_registering(bench);
    let before = bench.picture();
    bench.call("stash.push", json!({ "message": null })).await;
    let stash = bench.test.git(&["rev-parse", "stash@{0}"]);
    let outcome = bench.call("stash.pop", json!({ "stash": stash })).await;
    assert_eq!(outcome["kind"], "done");
    assert_eq!(bench.picture(), before);
}
