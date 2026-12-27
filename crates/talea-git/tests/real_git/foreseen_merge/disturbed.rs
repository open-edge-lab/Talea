//! Unioni calcolate prima, con qualcosa che si mette di mezzo: un file occupato, un commit, Talea che si chiude.

use talea_git::{GitError, Rewrite};
use talea_testkit::TestRepository;

use super::{LEFT_TO_GIT, Merging, SHAPES, Work};

/// Un altro programma tiene aperto un file, e l'unione si ferma a metà. Se nessuno rimediasse, il commit non deve
/// scartare il lavoro dell'altro branch.
#[cfg(windows)]
#[tokio::test]
async fn half_a_merge_cannot_be_concluded_by_mistake() {
    use std::os::windows::fs::OpenOptionsExt;

    let merging = Merging::new(
        |test| {
            test.write("new.txt", "topic\n");
            test.write("one/first.txt", "TOPIC\n");
        },
        |test| test.write("two/other.txt", "MAIN\n"),
    );
    let merging = merging.await;
    let Some(foreseen) = merging.foresee().await else {
        return;
    };
    let mut options = std::fs::File::options();
    let place = merging.test.work_tree().join("one/first.txt");
    let held = options.read(true).share_mode(3).open(place).unwrap();
    let staged = merging.test.git(&["ls-files", "--stage"]);
    assert!(merging.merge(&foreseen).await.is_err());
    drop(held);
    // Lo stage cambia tutto insieme, o per niente. E per git non c'è nulla da concludere.
    assert_eq!(merging.test.git(&["ls-files", "--stage"]), staged);
    merging.assert_not_started();
}

/// Qualcosa finisce in stage mentre si prepara l'unione: non deve entrare nel suo commit.
#[tokio::test]
async fn what_is_staged_in_the_meantime_does_not_enter_the_merge() {
    let merging = Merging::new(SHAPES[0].1, SHAPES[0].2).await;
    let foreseen = merging.foresee().await.unwrap_or(LEFT_TO_GIT);
    merging.test.write("one/second.txt", "mine\n");
    merging.test.git(&["add", "one/second.txt"]);
    let before = merging.picture();
    let outcome = merging.merge(&foreseen).await.unwrap();
    assert!(matches!(outcome, Rewrite::Blocked { .. }), "{outcome:?}");
    assert_eq!(merging.picture(), before);
    merging.assert_not_started();
}

/// Un commit creato dal terminale mentre Talea calcola: il risultato non lo contiene, e scrivendolo sparirebbe.
#[tokio::test]
async fn a_commit_made_in_the_meantime_is_not_reverted() {
    let merging = Merging::new(SHAPES[0].1, SHAPES[0].2).await;
    let Some(foreseen) = merging.foresee().await else {
        return;
    };
    merging.test.write("two/other.txt", "FIX\n");
    merging.test.write("two/work.txt", "hours of work\n");
    merging.test.commit("Fix");
    let before = merging.picture();
    let outcome = merging.merge(&foreseen).await;
    assert!(
        matches!(outcome, Err(GitError::Outdated { .. })),
        "{outcome:?}"
    );
    assert_eq!(merging.picture(), before);
    assert_eq!(merging.test.git(&["log", "-1", "--format=%s"]), "Fix");
    merging.assert_not_started();
}

/// Un filtro che aspetta `../go`: tiene aperto il momento in cui l'unione scrive i file.
fn with_slow_filter(test: &TestRepository) {
    let slow = "touch ../running; while [ ! -e ../go ]; do sleep 0.05; done; cat";
    for (name, value) in [("smudge", slow), ("clean", "cat")] {
        test.git(&["config", &format!("filter.slow.{name}"), value]);
    }
}

/// Talea si chiude, in ordine o no, mentre git unisce: nessuno legge più che cosa scrive, e git va avanti da solo. Alla
/// fine deve esserci ciò che ci sarebbe comunque stato.
#[tokio::test]
async fn a_merge_goes_on_when_nobody_waits_for_it() {
    const SLOW: &str = "*.big filter=slow\n";
    let shapes: [(Work, Work); 2] = [
        (
            |test| {
                test.write(".gitattributes", SLOW);
                test.write("pic.big", "big\n");
                test.write("one/first.txt", "TOPIC\n");
            },
            |test| test.write("one/first.txt", "MAIN\n"),
        ),
        (
            |test| {
                test.write(".gitattributes", SLOW);
                test.write("pic.big", "big\n");
            },
            |test| test.write("one/first.txt", "MAIN\n"),
        ),
    ];
    for (theirs, ours) in shapes {
        let (one, other) = tokio::join!(Merging::new(theirs, ours), Merging::new(theirs, ours));
        for merging in [&one, &other] {
            with_slow_filter(&merging.test);
        }
        std::fs::write(other.test.parent().join("go"), "").unwrap();
        let expected = other.merge(&LEFT_TO_GIT).await.unwrap();
        let Some(foreseen) = one.foresee().await else {
            return;
        };
        tokio::select! {
            outcome = one.merge(&foreseen) => panic!("{outcome:?}"),
            () = one.test.wait_for("running") => {}
        }
        std::fs::write(one.test.parent().join("go"), "").unwrap();
        let is_over = |test: &TestRepository| {
            let ended = if expected == Rewrite::Conflicts {
                test.read(".git/AUTO_MERGE").is_some() && test.read(".git/MERGE_MODE").is_some()
            } else {
                test.git(&["log", "-1", "--format=%s"]) == "Merge"
            };
            ended && test.read(".git/index.lock").is_none()
        };
        let mut tries = 0;
        while !is_over(&one.test) {
            tries += 1;
            assert!(tries < 200, "{expected:?}: the merge does not end");
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        assert_eq!(one.picture(), other.picture(), "{expected:?}");
        let is_announced = one.test.read(".git/MERGE_HEAD").is_some();
        assert_eq!(is_announced, expected == Rewrite::Conflicts);
    }
}

/// Fra le impostazioni di un branch si può chiedere di non registrare le sue unioni. Dal terminale poi le si conclude, ma
/// chi usa Talea si aspetta che un'unione sia finita.
#[tokio::test]
async fn options_of_a_branch_do_not_leave_a_merge_halfway() {
    for option in ["--no-commit", "--squash"] {
        for is_foreseen in [true, false] {
            let merging = Merging::new(SHAPES[0].1, SHAPES[0].2).await;
            let foreseen = merging.foresee().await.filter(|_| is_foreseen);
            merging
                .test
                .git(&["config", "branch.main.mergeOptions", option]);
            let foreseen = foreseen.unwrap_or(LEFT_TO_GIT);
            let outcome = merging.merge(&foreseen).await.unwrap();
            assert_eq!(outcome, Rewrite::Done, "{option}");
            let parents = merging.test.git(&["log", "-1", "--format=%P"]);
            assert_eq!(parents.split(' ').count(), 2, "{option}");
            merging.assert_not_started();
        }
    }
}
