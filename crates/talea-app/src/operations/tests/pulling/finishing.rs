//! La fine di un pull, quando le mie modifiche si scontrano con ciò che è arrivato: che cosa resta, e quando lo stash
//! non serve più.

use serde_json::{Value, json};

use super::choosing::choice;
use super::{Team, lines, undo};
use crate::operations::tests::bench::{conflicts, done};

/// Un collega ha cambiato una mia riga e un'altra più in basso. Io ne ho anche una solo mia.
async fn clash() -> Team {
    let team = super::team().await;
    let theirs = lines(&[(2, "THEIRS"), (11, "THEIRS ALONE")]);
    team.colleague_sends("shared.txt", &theirs);
    team.fetch().await;
    let mine = lines(&[(2, "MINE"), (6, "MINE ALONE")]);
    team.bench.test.write("shared.txt", &mine);
    team
}

#[tokio::test]
async fn what_does_not_clash_stays() {
    for (side, first) in [("ours", "THEIRS"), ("theirs", "MINE")] {
        for is_restarted in [false, true] {
            let mut team = clash().await;
            let before = team.bench.picture();
            assert_eq!(team.pull("merge").await, conflicts());
            if is_restarted {
                team.bench = team.bench.restarted().await;
            }
            let bench = &team.bench;
            bench
                .call("conflict.choose", choice("shared.txt", side))
                .await;
            assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
            let whole = lines(&[(2, first), (6, "MINE ALONE"), (11, "THEIRS ALONE")]);
            assert_eq!(bench.text("shared.txt").unwrap(), whole, "{side}");
            assert_eq!(bench.stashes(), 0, "{side}");
            if !is_restarted {
                undo(bench).await;
                assert_eq!(bench.picture(), before, "{side}");
            }
        }
    }
}

/// Dal terminale si ricomincia da capo: le mie modifiche sono solo nello stash, e "Fatto" non deve eliminarlo.
#[tokio::test]
async fn a_stash_that_is_still_needed_stays() {
    let ways: [&[&str]; 3] = [
        &["reset", "--quiet", "--hard"],
        &["checkout", "--quiet", "HEAD", "--", "."],
        &["checkout", "--quiet", "--force", "-B", "elsewhere"],
    ];
    for way in ways {
        for is_restarted in [false, true] {
            let mut team = clash().await;
            team.pull("merge").await;
            if is_restarted {
                team.bench = team.bench.restarted().await;
            }
            let bench = &team.bench;
            bench.terminal(way);
            let outcome = bench.call("paused.continue", json!({})).await;
            assert_eq!(outcome, done(true), "{way:?}");
            assert_eq!(bench.status().await["paused"], Value::Null, "{way:?}");
            let kept = bench.taken_from_stash("shared.txt");
            assert!(kept.contains("MINE ALONE"), "{way:?}");
        }
    }
}

/// In un altro file un collega ha fatto proprio la mia modifica: tornando non ne resta nulla, ed è giusto così.
#[tokio::test]
async fn the_same_change_of_a_colleague_does_not_keep_the_stash() {
    for is_restarted in [false, true] {
        let mut team = clash().await;
        let same = lines(&[(4, "SAME")]);
        team.colleague_sends("other.txt", &same);
        team.fetch().await;
        team.bench.test.write("other.txt", &same);
        team.pull("merge").await;
        if is_restarted {
            team.bench = team.bench.restarted().await;
        }
        let bench = &team.bench;
        bench
            .call("conflict.choose", choice("shared.txt", "ours"))
            .await;
        assert_eq!(bench.call("paused.continue", json!({})).await, done(false));
        assert_eq!(bench.stashes(), 0);
    }
}

/// In un'unione di prima, conclusa dal terminale, avevo scelto una versione dello stesso file: non vuol dire che lo
/// abbia fatto anche adesso.
#[tokio::test]
async fn a_choice_of_an_earlier_merge_does_not_count() {
    let team = super::team().await;
    let bench = &team.bench;
    let git = |arguments: &[&str]| bench.test.git(arguments);
    git(&["switch", "--quiet", "--create", "topic"]);
    bench.test.write("shared.txt", &lines(&[(9, "TOPIC")]));
    bench.test.commit("Topic");
    git(&["switch", "--quiet", "main"]);
    bench.test.write("shared.txt", &lines(&[(9, "MAIN")]));
    bench.test.commit("Main");
    let topic = json!({ "kind": "local", "name": "topic" });
    let merge = json!({ "branch": topic, "localChanges": "keep" });
    assert_eq!(bench.call("merge.start", merge).await, conflicts());
    bench
        .call("conflict.choose", choice("shared.txt", "ours"))
        .await;
    git(&["commit", "--quiet", "--no-edit"]);

    team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
    team.fetch().await;
    bench
        .test
        .write("shared.txt", &lines(&[(2, "MINE"), (9, "MAIN")]));
    assert_eq!(team.pull("merge").await, conflicts());
    bench.terminal(&["checkout", "--quiet", "HEAD", "--", "."]);
    assert_eq!(bench.call("paused.continue", json!({})).await, done(true));
    assert!(bench.taken_from_stash("shared.txt").contains("MINE"));
}

/// Avevo già scelto, poi dal terminale ho ricominciato da capo: non c'è più nemmeno la scelta.
#[tokio::test]
async fn a_choice_that_was_thrown_away_does_not_count() {
    let ways: [&[&str]; 3] = [
        &["reset", "--quiet", "--hard"],
        &["checkout", "--quiet", "HEAD", "--", "."],
        &["checkout", "--quiet", "--force", "-B", "elsewhere"],
    ];
    for (index, way) in ways.into_iter().enumerate() {
        let mut team = clash().await;
        team.pull("merge").await;
        let mine = choice("shared.txt", "theirs");
        team.bench.call("conflict.choose", mine).await;
        if index != 1 {
            team.bench = team.bench.restarted().await;
        }
        let bench = &team.bench;
        bench.terminal(way);
        let outcome = bench.call("paused.continue", json!({})).await;
        assert_eq!(outcome, done(true), "{way:?}");
        let kept = bench.taken_from_stash("shared.txt");
        assert!(kept.contains("MINE ALONE"), "{way:?}");
    }
}

/// Ho scelto la versione arrivata e ci ho ripensato con Annulla, poi ho ricominciato da capo: la scelta non vale più.
#[tokio::test]
async fn a_choice_that_was_undone_does_not_count() {
    let team = super::team().await;
    team.colleague_sends("shared.txt", &lines(&[(2, "THEIRS")]));
    team.fetch().await;
    let bench = &team.bench;
    let mine = lines(&[(2, "MINE ALONE")]);
    bench.test.write("shared.txt", &mine);
    assert_eq!(team.pull("merge").await, conflicts());
    let arrived = choice("shared.txt", "ours");
    bench.call("conflict.choose", arrived).await;
    bench.call("undo.last", json!({})).await;
    bench.terminal(&["reset", "--quiet", "--hard"]);
    assert_eq!(bench.call("paused.continue", json!({})).await, done(true));
    let kept = bench.taken_from_stash("shared.txt");
    assert!(kept.contains("MINE ALONE"));
}

/// Ho ricominciato da capo e ho già riscritto qualcosa: il file è cambiato, ma il lavoro di prima è solo nello stash.
#[tokio::test]
async fn new_work_does_not_stand_for_the_old_one() {
    for is_restarted in [false, true] {
        let mut team = clash().await;
        team.pull("merge").await;
        if is_restarted {
            team.bench = team.bench.restarted().await;
        }
        let bench = &team.bench;
        bench.terminal(&["reset", "--quiet", "--hard"]);
        let arrived = bench.text("shared.txt").unwrap();
        bench.test.write("shared.txt", &format!("{arrived}again\n"));
        let outcome = bench.call("paused.continue", json!({})).await;
        assert_eq!(outcome, done(true));
        let kept = bench.taken_from_stash("shared.txt");
        assert!(kept.contains("MINE ALONE"));
    }
}

/// Talea si è chiusa mentre annullavo il pull: i conflitti sembrano risolti, ma nel file ci sono ancora i loro segni.
#[tokio::test]
async fn a_file_that_still_shows_both_versions_is_not_finished() {
    let team = clash().await;
    team.pull("merge").await;
    let bench = team.bench.restarted().await;
    bench.terminal(&["add", "shared.txt"]);
    assert!(bench.text("shared.txt").unwrap().contains("<<<<<<<"));
    let outcome = bench.call("paused.continue", json!({})).await;
    assert_eq!(outcome, done(true));
    assert!(bench.taken_from_stash("shared.txt").contains("MINE ALONE"));
}

/// Il collega ha dato un altro nome al file che stavo cambiando: le mie righe sono tornate lì, e lo stash non lo dice.
#[tokio::test]
async fn a_renamed_file_does_not_hide_a_stash_that_is_still_needed() {
    for (way, is_needed) in [("reset", true), ("ours", false), ("theirs", false)] {
        let team = super::team().await;
        team.colleague.git(&["mv", "shared.txt", "renamed.txt"]);
        team.colleague_sends("renamed.txt", &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        let bench = &team.bench;
        let mine = lines(&[(2, "MINE"), (6, "MINE ALONE")]);
        bench.test.write("shared.txt", &mine);
        assert_eq!(team.pull("merge").await, conflicts());
        if is_needed {
            bench.terminal(&["reset", "--quiet", "--hard"]);
        } else {
            let chosen = choice("renamed.txt", way);
            bench.call("conflict.choose", chosen).await;
        }
        let outcome = bench.call("paused.continue", json!({})).await;
        assert_eq!(outcome, done(is_needed), "{way}");
        if is_needed {
            assert!(bench.taken_from_stash("shared.txt").contains("MINE ALONE"));
        } else {
            let whole = bench.text("renamed.txt").unwrap();
            assert!(whole.contains("MINE ALONE"), "{way}");
        }
    }
}

/// Al posto di un mio file nuovo il collega ha messo una cartella: git dà al mio un altro nome.
#[tokio::test]
async fn a_file_moved_beside_a_folder_does_not_hide_a_stash_that_is_still_needed() {
    let team = super::team().await;
    team.colleague_sends("new.txt/inner.txt", "theirs\n");
    team.fetch().await;
    let bench = &team.bench;
    bench.test.write("new.txt", "MINE ALONE\n");
    bench.terminal(&["add", "new.txt"]);
    assert_eq!(team.pull("merge").await, conflicts());
    bench.terminal(&["reset", "--quiet", "--hard"]);
    bench.terminal(&["clean", "--quiet", "--force"]);
    assert_eq!(bench.call("paused.continue", json!({})).await, done(true));
}
