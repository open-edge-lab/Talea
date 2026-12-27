//! Io e un collega abbiamo cambiato le stesse righe: le mie modifiche tornano, e per ogni file scelgo.

use serde_json::{Value, json};
use talea_core::ErrorCode;

use super::{Team, lines, received, undo};
use crate::operations::tests::bench::{Bench, conflicts, done};

/// Un collega ha inviato la sua riga, e io ho la mia: una in stage, e altre due solo nella cartella.
pub async fn clash(is_apart: bool) -> Team {
    let team = super::team().await;
    let bench = &team.bench;
    if is_apart {
        bench.test.write("mine.txt", "mine\n");
        bench.test.commit("Mine");
    }
    team.colleague.write("shared.txt", &lines(&[(2, "THEIRS")]));
    team.colleague.write("other.txt", &lines(&[(2, "THEIRS")]));
    team.colleague_sends("third.txt", &lines(&[(11, "THEIRS")]));
    team.fetch().await;
    for name in ["shared.txt", "third.txt"] {
        bench.test.write(name, &lines(&[(2, "STAGED")]));
        bench.test.git(&["add", name]);
        bench
            .test
            .write(name, &lines(&[(2, "STAGED"), (5, "WORK")]));
    }
    bench.test.write("other.txt", &lines(&[(2, "WORK")]));
    bench.test.write("new.txt", "WORK\n");
    team
}

/// File in conflitto, separati da una virgola.
pub async fn open_conflicts(bench: &Bench) -> String {
    let status = bench.status().await;
    let files = status["conflicted"].as_array().unwrap().iter();
    let names = files.map(|file| file["path"].as_str().unwrap().to_owned());
    names.collect::<Vec<_>>().join(", ")
}

pub fn choice(name: &str, side: &str) -> Value {
    json!({ "path": name, "side": side })
}

#[tokio::test]
async fn my_changes_wait_for_a_choice() {
    for way in ["merge", "rebase"] {
        for is_apart in [false, true] {
            let case = format!("{way}, apart: {is_apart}");
            let team = clash(is_apart).await;
            let bench = &team.bench;
            let before = bench.picture();
            assert_eq!(
                team.pull(way).await,
                json!({ "kind": "conflicts" }),
                "{case}"
            );

            let status = bench.status().await;
            assert_eq!(status["paused"]["kind"], "work_return", "{case}");
            assert_eq!(open_conflicts(bench).await, "other.txt, shared.txt");
            // Finché non si è scelto sono anche in uno stash, e gli altri file sono già a posto.
            assert_eq!(bench.stashes(), 1, "{case}");
            assert_eq!(bench.text("new.txt").as_deref(), Some("WORK\n"));
            let joined = lines(&[(2, "STAGED"), (5, "WORK"), (11, "THEIRS")]);
            assert_eq!(bench.text("third.txt").unwrap(), joined, "{case}");
            let refused = bench.try_call("paused.continue", json!({})).await;
            assert_eq!(refused, Err(ErrorCode::ConflictsLeft), "{case}");
            assert_eq!(team.pull_refused(way).await, ErrorCode::OperationPaused);

            // `ours` è ciò che c'era già, cioè quello che è arrivato.
            bench
                .call("conflict.choose", choice("shared.txt", "theirs"))
                .await;
            bench
                .call("conflict.choose", choice("other.txt", "ours"))
                .await;
            // Di `shared.txt` in stage c'era una versione che non sta su quella arrivata.
            assert_eq!(
                bench.call("paused.continue", json!({})).await,
                done(true),
                "{case}"
            );
            assert_eq!(bench.status().await["paused"], Value::Null, "{case}");
            let mine = lines(&[(2, "STAGED"), (5, "WORK")]);
            assert_eq!(bench.text("shared.txt").unwrap(), mine, "{case}");
            assert_eq!(
                bench.text("other.txt").unwrap(),
                lines(&[(2, "THEIRS")]),
                "{case}"
            );
            let staged = bench.test.git(&["diff", "--cached", "--name-only"]);
            assert_eq!(staged, "third.txt", "{case}");
            assert_eq!(bench.stashes(), 1, "{case}");

            assert_eq!(bench.next_undo().await, "pulled", "{case}");
            undo(bench).await;
            assert_eq!(bench.picture(), before, "{case}");
            assert_eq!(bench.stashes(), 0, "{case}");
        }
    }
}

/// Senza versioni diverse in stage non resta nulla da parte.
#[tokio::test]
async fn once_i_have_chosen_nothing_is_left_behind() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
    team.fetch().await;
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    bench.test.write("other.txt", &lines(&[(2, "STAGED")]));
    bench.test.git(&["add", "other.txt"]);
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    // Risolto a mano, tenendo qualcosa di tutti e due.
    let joined = lines(&[(2, "THEIRS and WORK")]);
    bench.test.write("shared.txt", &joined);
    let resolved = json!({ "path": "shared.txt" });
    bench.call("conflict.resolve", resolved).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.text("shared.txt").unwrap(), joined);
    // In stage torna ciò che c'era, e il file appena risolto non ci si aggiunge.
    let staged = bench.test.git(&["diff", "--cached", "--name-only"]);
    assert_eq!(staged, "other.txt");
    assert_eq!(bench.stashes(), 0);

    // Tornando indietro, ciò che ho scritto per risolvere si ritrova.
    let undone = bench.call("undo.last", json!({})).await;
    assert_eq!(undone["areChoicesStashed"], true);
    assert_eq!(bench.stashes(), 1);
    assert_eq!(
        bench.test.git(&["show", "stash@{0}:shared.txt"]) + "\n",
        joined
    );
    bench.test.git(&["stash", "drop", "--quiet"]);
    assert_eq!(bench.picture(), before);
}

/// Prima si uniscono i commit, poi tornano le modifiche: ci si può scontrare due volte.
#[tokio::test]
async fn commits_and_changes_can_both_clash() {
    let team = super::team().await;
    let bench = &team.bench;
    bench.test.write("other.txt", &lines(&[(2, "MINE")]));
    bench.test.commit("Mine");
    team.colleague.write("shared.txt", &lines(&[(2, "THEIRS")]));
    team.colleague_sends("other.txt", &lines(&[(2, "THEIRS")]));
    team.fetch().await;
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    let before = bench.picture();
    for way in ["merge", "rebase"] {
        assert_eq!(team.pull(way).await["kind"], "conflicts", "{way}");
        assert_eq!(open_conflicts(bench).await, "other.txt", "{way}");
        assert_eq!(bench.text("shared.txt").unwrap(), lines(&[(2, "THEIRS")]));
        bench
            .call("conflict.choose", choice("other.txt", "theirs"))
            .await;
        assert_eq!(bench.call("paused.continue", json!({})).await, conflicts());
        assert_eq!(open_conflicts(bench).await, "shared.txt", "{way}");
        bench
            .call("conflict.choose", choice("shared.txt", "theirs"))
            .await;
        assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
        assert_eq!(bench.text("shared.txt").unwrap(), lines(&[(2, "WORK")]));
        undo(bench).await;
        assert_eq!(bench.picture(), before, "{way}");
    }
}

/// Lo stesso nome per due file nuovi, uno mio e uno di un collega.
#[tokio::test]
async fn two_new_files_with_the_same_name_are_a_choice() {
    for is_staged in [false, true] {
        let team = super::team().await;
        let bench = &team.bench;
        team.colleague_sends("new.txt", "THEIRS\n");
        team.fetch().await;
        bench.test.write("new.txt", "WORK\n");
        bench.test.write("another.txt", "WORK\n");
        if is_staged {
            bench.test.git(&["add", "new.txt"]);
        }
        let before = bench.picture();
        assert_eq!(team.pull("merge").await["kind"], "conflicts");
        assert_eq!(open_conflicts(bench).await, "new.txt");
        let shown = bench.text("new.txt").unwrap();
        assert!(
            shown.contains("WORK\n") && shown.contains("THEIRS\n"),
            "{shown}"
        );
        bench
            .call("conflict.choose", choice("new.txt", "theirs"))
            .await;
        assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
        assert_eq!(bench.text("new.txt").as_deref(), Some("WORK\n"));
        let staged = bench.test.git(&["diff", "--cached", "--name-only"]);
        assert_eq!(staged, if is_staged { "new.txt" } else { "" });
        undo(bench).await;
        assert_eq!(bench.picture(), before, "staged: {is_staged}");
    }
}

/// Uguali, non c'è nulla da scegliere.
#[tokio::test]
async fn the_same_change_is_not_a_clash() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague.write("shared.txt", &lines(&[(2, "SAME")]));
    team.colleague_sends("new.txt", "SAME\n");
    team.fetch().await;
    bench.test.write("shared.txt", &lines(&[(2, "SAME")]));
    bench.test.write("new.txt", "SAME\n");
    let before = bench.picture();
    assert_eq!(team.pull("merge").await, received(1));
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}
