//! Operazioni ferme a metà, iniziate da un altro programma.

use talea_core::{CommitId, PausedOperation};
use talea_testkit::TestRepository;

use super::status_of;

/// Due branch che cambiano la stessa riga. `topic` ha anche un secondo commit, senza conflitti.
pub fn diverge(test: &TestRepository) {
    test.write("shared.txt", "a\nb\nc\n");
    test.commit("Base");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("shared.txt", "a\ntopic\nc\n");
    test.commit("Topic one");
    test.write("other.txt", "other\n");
    test.commit("Topic two");
    test.git(&["switch", "--quiet", "main"]);
    test.write("shared.txt", "a\nmain\nc\n");
    test.commit("Main one");
}

pub fn commit(test: &TestRepository, name: &str) -> CommitId {
    CommitId::parse(&test.git(&["rev-parse", name])).unwrap()
}

async fn paused(test: &TestRepository) -> Option<PausedOperation> {
    status_of(test.work_tree()).await.unwrap().paused
}

#[tokio::test]
async fn every_kind_of_pause_is_recognised() {
    // Con le tabelle alcuni riferimenti speciali non sono file.
    for test in [
        TestRepository::unborn(),
        TestRepository::unborn_with_tables(),
    ] {
        diverge(&test);
        let topic = commit(&test, "topic");
        let first = commit(&test, "topic~1");
        assert_eq!(paused(&test).await, None);

        test.git_expecting_failure(&["merge", "topic"]);
        let merge = PausedOperation::Merge {
            from: Some("topic".to_owned()),
            commit: topic,
        };
        assert_eq!(paused(&test).await, Some(merge));
        test.git(&["merge", "--abort"]);

        test.git_expecting_failure(&["cherry-pick", "topic~1", "topic"]);
        let pick = PausedOperation::CherryPick {
            commit: Some(first),
            remaining: 1,
        };
        assert_eq!(paused(&test).await, Some(pick));
        // Un commit fatto dal terminale conclude il primo, ma il secondo deve ancora arrivare.
        test.write("shared.txt", "a\nboth\nc\n");
        test.commit("Resolved");
        let rest = PausedOperation::CherryPick {
            commit: None,
            remaining: 1,
        };
        assert_eq!(paused(&test).await, Some(rest));
        test.git(&["cherry-pick", "--quit"]);
        assert_eq!(paused(&test).await, None);

        test.git_expecting_failure(&["revert", "--no-edit", "main~1"]);
        let revert = PausedOperation::Revert {
            commit: Some(commit(&test, "main~1")),
            remaining: 0,
        };
        assert_eq!(paused(&test).await, Some(revert));
        test.git(&["revert", "--abort"]);

        test.git(&["switch", "--quiet", "topic"]);
        test.git_expecting_failure(&["rebase", "main"]);
        let rebase = PausedOperation::Rebase {
            branch: Some("topic".to_owned()),
            onto: commit(&test, "main"),
            commit: Some(first),
            step: 1,
            total: 2,
        };
        assert_eq!(paused(&test).await, Some(rebase));
        test.git(&["rebase", "--abort"]);
        assert_eq!(paused(&test).await, None);
    }
}
