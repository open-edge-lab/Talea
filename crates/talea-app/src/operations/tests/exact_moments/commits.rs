//! Commit creati dal terminale proprio fra due passi di Talea, e branch che si spostano insieme.

use serde_json::json;
use talea_git::faults::{Fault, Step};
use talea_testkit::TestRepository;

use super::{Elsewhere, Find, Moment, last};
use crate::operations::tests::bench::{
    Bench, conflicts, done, merge_topic as merge, rebase_topic as rebase, with_conflict,
    with_two_stories,
};
use crate::operations::tests::pulling::{self, lines};

/// Una versione che era in stage torna sopra al commit che è appena arrivato dal terminale, non al suo posto.
#[tokio::test]
async fn what_was_staged_does_not_take_away_a_commit_made_right_then() {
    let team = async || {
        let team = pulling::team().await;
        team.colleague_sends("other.txt", &lines(&[(2, "THEIRS")]));
        team.fetch().await;
        let test = &team.bench.test;
        test.write("other.txt", &lines(&[(9, "MINE")]));
        test.write("shared.txt", &lines(&[(9, "STAGED")]));
        test.git(&["add", "shared.txt"]);
        test.write("shared.txt", &lines(&[(9, "STAGED"), (12, "WORK")]));
        team
    };
    let (team, twin) = (team().await, team().await);
    let bench = &team.bench;
    let coming_back = Moment {
        operation: "pull.merge",
        input: json!({}),
        step: Step::Changing,
        // Dopo che lo stash è tornato lo si elimina.
        find: |names| last(&names[..last(names, "stash")?], "stash"),
    };
    let committing = Elsewhere::of(bench).does(|here| {
        here.write("shared.txt", &lines(&[(4, "COMMITTED")]));
        here.git(&["commit", "--quiet", "--all", "--message", "Fix"]);
    });
    let outcome = coming_back.with(bench, &twin.bench, committing).await;
    let staged = bench.test.git(&["show", ":shared.txt"]) + "\n";
    assert!(staged.contains("COMMITTED"), "{outcome:?}\n{staged}");
    let everything = lines(&[(4, "COMMITTED"), (9, "STAGED"), (12, "WORK")]);
    assert_eq!(bench.text("shared.txt"), Some(everything), "{outcome:?}");
}

/// Un commit fatto dal terminale appena Talea ha creato il suo.
#[tokio::test]
async fn undo_of_a_commit_keeps_one_made_right_after() {
    let moments: [Find; 2] = [
        |names| Some(last(names, "log")? - 1),
        |names| last(names, "log"),
    ];
    for (index, find) in moments.into_iter().enumerate() {
        let ready = || {
            let test = TestRepository::with_commit();
            test.write("mine.txt", "mine\n");
            test
        };
        let (bench, twin) = (Bench::new(ready()).await, Bench::new(ready()).await);
        let looking = Moment {
            operation: "commit.create",
            input: json!({ "message": "Mine", "files": ["mine.txt"] }),
            step: Step::Reading,
            find,
        };
        let committing = Elsewhere::of(&bench).does(|here| {
            let commit = ["commit", "--quiet", "--allow-empty", "--message", "Fix"];
            here.git(&commit);
        });
        let outcome = looking.with(&bench, &twin, committing).await;
        assert!(outcome.is_ok(), "{index}: {outcome:?}");
        let undone = bench.try_call("undo.last", json!({})).await;
        let subjects = bench.subjects();
        assert!(
            subjects.starts_with("Fix, Mine"),
            "{index}: {undone:?} {subjects}"
        );
    }
}

/// Un commit fatto dal terminale appena l'operazione è riuscita, mentre Talea guarda dove è arrivata.
#[tokio::test]
async fn undo_keeps_a_commit_made_right_after_the_operation() {
    // Prima di leggere dove si trova la testa, e poi chi l'ha spostata.
    let moments: [Find; 2] = [
        |names| Some(last(names, "log")? - 1),
        |names| last(names, "log"),
    ];
    for (index, find) in moments.into_iter().enumerate() {
        let (bench, twin) = (
            Bench::new(with_two_stories()).await,
            Bench::new(with_two_stories()).await,
        );
        let looking = Moment {
            operation: "merge.start",
            input: merge("keep"),
            step: Step::Reading,
            find,
        };
        let committing = Elsewhere::of(&bench).does(|here| {
            let commit = ["commit", "--quiet", "--allow-empty", "--message", "Fix"];
            here.git(&commit);
        });
        let outcome = looking.with(&bench, &twin, committing).await;
        assert_eq!(outcome, Ok(done(false)), "{index}");
        let undone = bench.try_call("undo.last", json!({})).await;
        let subjects = bench.subjects();
        assert!(
            subjects.starts_with("Fix, "),
            "{index}: {undone:?} {subjects}"
        );
    }
}

/// `middle` si trova sotto a `main`, e un rebase li sposta insieme.
fn stacked() -> TestRepository {
    let test = with_two_stories();
    test.git(&["branch", "middle"]);
    test.write("top.txt", "top\n");
    test.commit("Top");
    test.git(&["config", "rebase.updateRefs", "true"]);
    test
}

/// Il rebase è riuscito, e ha spostato anche `middle`: se ciò che viene dopo non riesce restano insieme.
#[tokio::test]
async fn branches_moved_together_stay_together() {
    let (bench, twin) = (Bench::new(stacked()).await, Bench::new(stacked()).await);
    let before = twin.test.git(&["rev-parse", "middle"]);
    let looking = Moment {
        operation: "rebase.start",
        input: rebase("keep"),
        step: Step::Reading,
        find: |names| last(names, "for-each-ref"),
    };
    let outcome = looking.with(&bench, &twin, Fault::Fail).await;
    assert!(outcome.is_err(), "{outcome:?}");
    // Con la 2.37 git non conosce ancora questa impostazione.
    let is_moved = twin.test.git(&["rev-parse", "middle"]) != before;
    if is_moved {
        let parent = bench.test.git(&["rev-parse", "main~1"]);
        assert_eq!(bench.test.git(&["rev-parse", "middle"]), parent);
    }
}

/// Il rebase ha spostato anche `middle`, e poi l'utente lo ha eliminato o portato altrove: resta così, e il rebase si
/// annulla lo stesso.
#[tokio::test]
async fn a_branch_that_went_elsewhere_does_not_stop_an_undo() {
    for is_deleted in [true, false] {
        let bench = Bench::new(stacked()).await;
        let git = |arguments: &[&str]| bench.test.git(arguments);
        let before = git(&["rev-parse", "main"]);
        let outcome = bench.call("rebase.start", rebase("keep")).await;
        assert_eq!(outcome, done(false));
        if is_deleted {
            git(&["branch", "--quiet", "-D", "middle"]);
        } else {
            git(&["branch", "--quiet", "--force", "middle", "topic"]);
        }
        bench.call("undo.last", json!({})).await;
        assert_eq!(git(&["rev-parse", "main"]), before);
        let middle = git(&[
            "for-each-ref",
            "--format=%(objectname)",
            "refs/heads/middle",
        ]);
        let expected = if is_deleted {
            String::new()
        } else {
            git(&["rev-parse", "topic"])
        };
        assert_eq!(middle, expected);
    }
}

/// Saltando un commit, il file messo in stage in quell'istante finisce in un commit che non doveva nascere. Se poi il
/// rebase si ferma ancora e l'utente rinuncia, quel commit va raccontato come uno suo.
#[tokio::test]
async fn a_file_staged_while_skipping_is_not_lost_giving_up() {
    let clashing_twice = async || {
        let test = with_conflict();
        test.write("shared.txt", "MAIN AGAIN\nb\nc\nd\ne\nf\ng\nh\n");
        test.commit("Main again");
        let bench = Bench::new(test).await;
        bench.call("rebase.start", rebase("keep")).await;
        bench
    };
    let (bench, twin) = (clashing_twice().await, clashing_twice().await);
    let skipping = Moment {
        operation: "paused.skip",
        input: json!({}),
        step: Step::Changing,
        find: |names| last(names, "rebase"),
    };
    let staging = Elsewhere::of(&bench).does(|here| {
        here.write("later.txt", "later\n");
        here.git(&["add", "later.txt"]);
    });
    let outcome = skipping.with(&bench, &twin, staging).await;
    assert_eq!(outcome, Ok(conflicts()));
    let given_up = bench.call("paused.abort", json!({})).await;
    assert_eq!(given_up["strayCommits"], 1, "{given_up}");
    assert_eq!(bench.text("later.txt"), None);
    // Annulla ci torna.
    bench.call("undo.last", json!({})).await;
    assert_eq!(bench.text("later.txt").as_deref(), Some("later\n"));
}
