//! Ci ho ripensato: mentre scelgo fra le mie modifiche e quelle arrivate, torno a prima del pull.

use serde_json::{Value, json};

use super::choosing::{choice, clash, open_conflicts};
use super::{Team, lines};
use crate::operations::tests::bench::{self, Bench, blocked};
use crate::operations::tests::beside_others::WITHOUT_HOOKS;
use crate::operations::tests::meanwhile::{WAIT, call_and_act};

/// Risposta di un pull abbandonato.
fn abandoned(are_choices_stashed: bool) -> Value {
    if are_choices_stashed {
        bench::abandoned_with_choices(false)
    } else {
        bench::abandoned(false)
    }
}

async fn abandon(bench: &Bench) -> Value {
    bench.call("paused.abort", json!({})).await
}

#[tokio::test]
async fn everything_is_as_it_was_before_the_pull() {
    for way in ["merge", "rebase"] {
        for is_apart in [false, true] {
            let case = format!("{way}, apart: {is_apart}");
            let team = clash(is_apart).await;
            let bench = &team.bench;
            let before = bench.picture();
            assert_eq!(team.pull(way).await["kind"], "conflicts", "{case}");
            assert_eq!(abandon(bench).await, abandoned(false), "{case}");
            assert_eq!(bench.picture(), before, "{case}");
            assert_eq!(bench.stashes(), 0, "{case}");

            // Anche dopo aver cominciato a scegliere.
            assert_eq!(team.pull(way).await["kind"], "conflicts", "{case}");
            bench
                .call("conflict.choose", choice("shared.txt", "theirs"))
                .await;
            bench
                .call("conflict.choose", choice("other.txt", "ours"))
                .await;
            assert_eq!(abandon(bench).await, abandoned(false), "{case}");
            assert_eq!(bench.picture(), before, "{case}");
            assert_eq!(bench.stashes(), 0, "{case}");
        }
    }
}

/// Il pull aveva spostato anche `middle` (`rebase.updateRefs`, dalla versione 2.38). Mentre scelgo lo elimino: torna
/// indietro tutto il resto.
#[tokio::test]
async fn a_branch_deleted_in_the_meantime_does_not_stop_it() {
    let team = clash(true).await;
    let bench = &team.bench;
    bench.test.git(&["config", "rebase.updateRefs", "true"]);
    bench.test.git(&["branch", "middle", "HEAD"]);
    bench
        .test
        .git(&["commit", "--quiet", "--allow-empty", "--message", "Later"]);
    let before = bench.test.git(&["rev-parse", "HEAD"]);
    let mine = ["shared.txt", "other.txt"].map(|name| bench.text(name));
    assert_eq!(team.pull("rebase").await["kind"], "conflicts");
    // Alcune versioni non lasciano eliminare con `git branch` un branch che il rebase deve ancora spostare.
    bench.test.git(&["update-ref", "-d", "refs/heads/middle"]);
    assert_eq!(abandon(bench).await, abandoned(false));
    assert_eq!(bench.test.git(&["rev-parse", "HEAD"]), before);
    assert_eq!(
        ["shared.txt", "other.txt"].map(|name| bench.text(name)),
        mine
    );
    assert_eq!(bench.stashes(), 0);
    assert_eq!(bench.test.git(&["ls-files", "--unmerged"]), "");
}

/// Talea è stata chiusa mentre sceglievo.
#[tokio::test]
async fn it_can_be_abandoned_another_day() {
    let Team {
        server,
        bench,
        colleague,
    } = clash(true).await;
    let before = bench.picture();
    let outcome = bench.call("pull.merge", json!({})).await;
    assert_eq!(outcome["kind"], "conflicts");
    let bench = bench.restarted().await;
    assert_eq!(bench.status().await["paused"]["kind"], "work_return");
    assert_eq!(open_conflicts(&bench).await, "other.txt, shared.txt");
    let outcome = abandon(&bench).await;
    assert_eq!(outcome["isWorkStashed"], false);
    assert_eq!(outcome["isBranchBack"], true);
    // Non sapendo più che cosa ho scritto io, nel dubbio lo tiene da parte.
    for _ in 0..bench.stashes() {
        bench.test.git(&["stash", "drop", "--quiet"]);
    }
    assert_eq!(bench.picture(), before);
    drop((server, colleague));
}

/// Ciò che ho scritto per mettere d'accordo le due versioni non è in nessun commit.
#[tokio::test]
async fn what_i_wrote_to_choose_is_kept() {
    let team = clash(false).await;
    let bench = &team.bench;
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    let joined = lines(&[(2, "BOTH OF US")]);
    bench.test.write("shared.txt", &joined);
    assert_eq!(abandon(bench).await, abandoned(true));
    assert_eq!(bench.stashes(), 1);
    let known = bench.test.git(&["show", "stash@{0}:shared.txt"]) + "\n";
    assert_eq!(known, joined);
    let title = bench.test.git(&["log", "-1", "--format=%s", "stash@{0}"]);
    assert!(
        title.contains("what you wrote to solve the conflicts"),
        "{title}"
    );
    bench.test.git(&["stash", "drop", "--quiet"]);
    assert_eq!(bench.picture(), before);
}

/// Un file che non c'entra, cambiato mentre sceglievo.
#[tokio::test]
async fn other_work_is_not_lost() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague.write("shared.txt", &lines(&[(2, "THEIRS")]));
    team.colleague_sends("other.txt", &lines(&[(11, "THEIRS")]));
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    let edited = lines(&[(5, "LATER"), (11, "THEIRS")]);
    bench.test.write("other.txt", &edited);
    bench.test.write("third.txt", &lines(&[(5, "LATER")]));
    let before = bench.picture();
    assert_eq!(abandon(bench).await, blocked(&["other.txt"]));
    assert_eq!(bench.picture(), before);
    assert_eq!(open_conflicts(bench).await, "shared.txt");

    // Tolta quella, il resto rimane.
    bench.test.write("other.txt", &lines(&[(11, "THEIRS")]));
    assert_eq!(abandon(bench).await, abandoned(false));
    assert_eq!(bench.text("third.txt").unwrap(), lines(&[(5, "LATER")]));
    assert_eq!(bench.text("shared.txt").unwrap(), lines(&[(2, "WORK")]));
    assert_eq!(bench.text("other.txt").unwrap(), lines(&[]));
}

/// Con un commit fatto nel frattempo il branch non può tornare indietro: lo perderebbe.
#[tokio::test]
async fn a_commit_made_in_the_meantime_stays() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    bench.test.write("shared.txt", &lines(&[(2, "BOTH OF US")]));
    bench.test.git(&["add", "shared.txt"]);
    bench
        .test
        .git(&["commit", "--quiet", "--message", "Joined"]);
    let outcome = abandon(bench).await;
    assert_eq!(outcome["isBranchBack"], false);
    assert_eq!(outcome["isWorkStashed"], true);
    assert!(bench.subjects().starts_with("Joined, "));
    assert_eq!(bench.status().await["paused"], Value::Null);
    let known = bench.test.git(&["show", "stash@{0}:shared.txt"]) + "\n";
    assert_eq!(known, lines(&[(2, "WORK")]));
}

/// Lo stesso, se il commit arriva mentre il pull sta finendo: quando comincio a scegliere c'è già.
#[tokio::test]
async fn a_commit_made_while_the_pull_ends_stays() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
    team.fetch().await;
    bench.test.write("shared.txt", &lines(&[(2, "WORK")]));
    bench.user_hook("post-merge", WAIT);
    let pulled = call_and_act(bench, "pull.merge", json!({}), || {
        bench.test.write("fix.txt", "fix\n");
        bench.terminal(&["add", "fix.txt"]);
        let commit = ["commit", "--quiet", "--message", "Fix"];
        bench.terminal(&[WITHOUT_HOOKS, &commit].concat());
    });
    assert_eq!(pulled.await.unwrap()["kind"], "conflicts");
    let outcome = abandon(bench).await;
    assert_eq!(outcome["isBranchBack"], false);
    assert!(bench.subjects().starts_with("Fix, "));
    assert_eq!(bench.text("fix.txt").as_deref(), Some("fix\n"));
    let known = bench.test.git(&["show", "stash@{0}:shared.txt"]) + "\n";
    assert_eq!(known, lines(&[(2, "WORK")]));
}
