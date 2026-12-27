//! Un collega ha eliminato, spostato o sostituito con una cartella proprio il file su cui sto lavorando.

use serde_json::{Value, json};

use super::choosing::{choice, open_conflicts};
use super::{lines, undo};
use crate::operations::tests::bench::done;

/// La mia versione è in stage, e scelgo la sua: il file non c'è più da nessuna parte.
#[tokio::test]
async fn a_file_they_deleted_can_stay_deleted() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague.git(&["rm", "--quiet", "shared.txt"]);
    team.colleague_sends("other.txt", &lines(&[(2, "THEIRS")]));
    team.fetch().await;
    bench.test.write("shared.txt", &lines(&[(2, "STAGED")]));
    bench.test.git(&["add", "shared.txt"]);
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    assert_eq!(open_conflicts(bench).await, "shared.txt");
    let theirs = choice("shared.txt", "ours");
    bench.call("conflict.choose", theirs).await;
    assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
    assert_eq!(bench.text("shared.txt"), None);
    assert_eq!(bench.test.git(&["status", "--porcelain"]), "");
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}

/// Abbiamo dato entrambi un nome nuovo allo stesso file, e tengo il mio.
#[tokio::test]
async fn a_file_renamed_by_both_can_keep_my_name() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague.git(&["mv", "shared.txt", "theirs.txt"]);
    team.colleague_sends("other.txt", &lines(&[(2, "THEIRS")]));
    team.fetch().await;
    bench.test.git(&["mv", "shared.txt", "mine.txt"]);
    let mine = lines(&[(2, "WORK")]);
    bench.test.write("mine.txt", &mine);
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["kind"], "conflicts");
    let open = open_conflicts(bench).await;
    for name in open.split(", ") {
        bench.call("conflict.choose", choice(name, "theirs")).await;
    }
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome["kind"], "done", "{open}");
    assert_eq!(bench.status().await["paused"], Value::Null);
    assert_eq!(bench.text("mine.txt"), Some(mine));
    assert_eq!(bench.text("theirs.txt"), None);
    undo(bench).await;
    assert_eq!(bench.picture(), before);
}

/// Il mio file nuovo non ha più posto: resta nello stash, e Talea lo dice.
#[tokio::test]
async fn a_folder_in_the_place_of_my_new_file() {
    let team = super::team().await;
    let bench = &team.bench;
    team.colleague_sends("notes/theirs.txt", "THEIRS\n");
    team.fetch().await;
    bench.test.write("notes", "WORK\n");
    let before = bench.picture();
    assert_eq!(team.pull("merge").await["isWorkStashed"], true);
    assert_eq!(bench.text("notes/theirs.txt").as_deref(), Some("THEIRS\n"));
    let kept = bench.test.git(&["show", "stash@{0}^3:notes"]);
    assert_eq!(kept, "WORK");
    undo(bench).await;
    assert_eq!(bench.picture(), before);
    assert_eq!(bench.stashes(), 0);
}
