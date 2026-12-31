//! Aprire un conflitto preparato da altri.

use talea_core::{ConflictContent, RepositoryPath, WholeReason};
use talea_git::{discover_repository, read_conflict_content};

use super::Trap;
use crate::installed_git;

/// Programmi con cui git confronterebbe, unirebbe o convertirebbe un file.
#[tokio::test]
async fn reading_a_conflict_starts_no_program() {
    let trap = Trap::new();
    let test = &trap.test;
    test.write("file.txt", "base\n");
    test.commit("Base");
    test.git(&["switch", "--quiet", "--create", "topic"]);
    test.write("file.txt", "topic\n");
    test.commit("Topic");
    test.git(&["switch", "--quiet", "main"]);
    test.write("file.txt", "main\n");
    test.commit("Main");
    test.git_expecting_failure(&["merge", "topic"]);
    let command = trap.command("cat");
    for setting in [
        "diff.external",
        "diff.trap.command",
        "diff.trap.textconv",
        "filter.trap.clean",
        "filter.trap.smudge",
        "filter.trap.process",
        "merge.trap.driver",
        "core.pager",
    ] {
        test.git(&["config", setting, &command]);
    }
    test.git(&["config", "diff.interHunkContext", "100"]);
    let git = installed_git().await;
    let layout = discover_repository(&git, test.work_tree()).await.unwrap();
    let path = RepositoryPath::parse("file.txt").unwrap();
    // Anche `*`: due contenuti si confrontano senza un nome, e vale solo ciò che vale per tutti.
    test.write(".gitattributes", "* diff=trap filter=trap\n");
    let read = read_conflict_content(&git, &layout, &path).await;
    assert!(matches!(read, Ok(ConflictContent::Text { .. })), "{read:?}");
    trap.assert_not_run("reading a conflict");
    test.write(".gitattributes", "* diff=trap filter=trap merge=trap\n");
    let read = read_conflict_content(&git, &layout, &path).await;
    let reason = match &read {
        Ok(ConflictContent::Whole { reason, .. }) => Some(*reason),
        _ => None,
    };
    assert_eq!(reason, Some(WholeReason::KeptWhole), "{read:?}");
    trap.assert_not_run("asking how a file is merged");
    test.git(&["diff", "HEAD~1", "HEAD"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}
