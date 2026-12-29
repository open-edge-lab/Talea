//! Lettura delle differenze di un file.

use talea_core::{CommitId, FileDifference, PartKind, RepositoryPath};
use talea_git::{
    ComparedFile, GitError, GitVersion, discover_repository, read_commit_difference,
    read_conflicted_difference, read_staged_difference, read_unstaged_difference,
    read_untracked_file,
};
use talea_testkit::TestRepository;

use super::installed_git;

/// Quale differenza leggere.
enum Compare<'a> {
    LastCommit(&'a str),
    Renamed { from: &'a str, to: &'a str },
    Staged(&'a str),
    Unstaged(&'a str),
    Conflicted(&'a str),
    Untracked(&'a str),
}

async fn read(test: &TestRepository, compare: Compare<'_>) -> Result<FileDifference, GitError> {
    let git = installed_git().await;
    let repository = discover_repository(&git, test.work_tree()).await.unwrap();
    let previous = match compare {
        Compare::Renamed { from, .. } => RepositoryPath::parse(from),
        _ => None,
    };
    let (Compare::LastCommit(path)
    | Compare::Renamed { to: path, .. }
    | Compare::Staged(path)
    | Compare::Unstaged(path)
    | Compare::Conflicted(path)
    | Compare::Untracked(path)) = compare;
    let path = RepositoryPath::parse(path).unwrap();
    let file = ComparedFile {
        path: &path,
        previous_path: previous.as_ref(),
    };
    match compare {
        Compare::LastCommit(_) | Compare::Renamed { .. } => {
            let head = CommitId::parse(&test.git(&["rev-parse", "HEAD"])).unwrap();
            read_commit_difference(&git, &repository, head, None, file).await
        }
        Compare::Staged(_) => read_staged_difference(&git, &repository, file).await,
        Compare::Unstaged(_) => read_unstaged_difference(&git, &repository, &path).await,
        Compare::Conflicted(_) => read_conflicted_difference(&git, &repository, &path).await,
        Compare::Untracked(_) => read_untracked_file(&repository, &path).await,
    }
}

/// Differenza scritta come farebbe git: ` ` per le righe uguali, `-` e `+` per le altre.
async fn patch(test: &TestRepository, compare: Compare<'_>) -> Vec<String> {
    let FileDifference::Text { parts, .. } = read(test, compare).await.unwrap() else {
        panic!("the difference should be made of lines");
    };
    let lines = parts.iter().flat_map(|part| {
        let sign = match part.kind {
            PartKind::Same => ' ',
            PartKind::Removed => '-',
            PartKind::Added => '+',
        };
        part.lines.iter().map(move |line| format!("{sign}{line}"))
    });
    lines.collect()
}

fn numbered(count: usize) -> String {
    let lines: Vec<_> = (1..=count)
        .map(|number| format!("line {number}\n"))
        .collect();
    lines.concat()
}

#[tokio::test]
async fn the_whole_file_is_returned_around_the_changes() {
    let test = TestRepository::with_commit();
    test.write("long.txt", &numbered(200));
    test.commit("Long file");
    test.write(
        "long.txt",
        &numbered(200).replace("line 100\n", "changed\n"),
    );
    test.commit("Change the middle");

    let lines = patch(&test, Compare::LastCommit("long.txt")).await;

    assert_eq!(lines.len(), 201);
    assert_eq!(lines[0], " line 1");
    assert_eq!(lines[99..=100], ["-line 100", "+changed"]);
    assert_eq!(lines[200], " line 200");
}

#[tokio::test]
async fn renamed_file_is_compared_with_its_old_name() {
    let test = TestRepository::with_commit();
    test.write("prima [1].txt", &numbered(20));
    test.commit("File to rename");
    test.git(&["mv", "prima [1].txt", "dopo è [1].txt"]);
    test.write("dopo è [1].txt", &format!("{}more\n", numbered(20)));
    test.commit("Rename and change");

    let renamed = Compare::Renamed {
        from: "prima [1].txt",
        to: "dopo è [1].txt",
    };
    let lines = patch(&test, renamed).await;

    assert_eq!(lines.len(), 21);
    assert_eq!(lines[20], "+more");
}

#[tokio::test]
async fn staged_unstaged_and_new_files_are_separate() {
    let test = TestRepository::with_commit();
    test.write("README.md", "staged\n");
    test.git(&["add", "README.md"]);
    test.write("README.md", "staged\nlater\n");
    test.write("new.txt", "brand new\n");

    let staged = patch(&test, Compare::Staged("README.md")).await;
    assert_eq!(staged, ["-first", "+staged"]);
    let unstaged = patch(&test, Compare::Unstaged("README.md")).await;
    assert_eq!(unstaged, [" staged", "+later"]);
    let untracked = patch(&test, Compare::Untracked("new.txt")).await;
    assert_eq!(untracked, ["+brand new"]);
}

#[tokio::test]
async fn files_can_be_staged_before_the_first_commit() {
    let test = TestRepository::unborn();
    test.write("first.txt", "first\n");
    test.git(&["add", "first.txt"]);
    let staged = patch(&test, Compare::Staged("first.txt")).await;
    assert_eq!(staged, ["+first"]);
}

/// Con `autocrlf`, molto comune su Windows, le righe della cartella di lavoro finiscono in modo
/// diverso da quelle registrate: non è una modifica.
#[tokio::test]
async fn windows_line_endings_are_not_changes() {
    let test = TestRepository::with_commit();
    test.git(&["config", "core.autocrlf", "true"]);
    test.write("README.md", "first\r\nsecond\r\n");
    let lines = patch(&test, Compare::Unstaged("README.md")).await;
    assert_eq!(lines, [" first", "+second"]);
}

#[tokio::test]
async fn conflicted_file_is_compared_with_the_current_branch() {
    let test = TestRepository::with_commit();
    test.git(&["checkout", "--quiet", "-b", "theirs"]);
    test.write("README.md", "theirs\n");
    test.commit("Theirs");
    test.git(&["checkout", "--quiet", "main"]);
    test.write("README.md", "ours\n");
    test.commit("Ours");
    test.git_expecting_failure(&["merge", "theirs"]);

    let lines = patch(&test, Compare::Conflicted("README.md")).await;

    assert!(lines.contains(&" ours".to_owned()), "{lines:?}");
    assert!(lines.contains(&"+theirs".to_owned()), "{lines:?}");
}

#[tokio::test]
async fn content_that_cannot_be_shown_is_named() {
    let test = TestRepository::with_commit();
    test.write("image.png", "\u{0}\u{1}");
    test.write("huge.txt", &numbered(400_000));
    test.commit("Files that are not worth reading");

    let binary = read(&test, Compare::LastCommit("image.png")).await;
    assert_eq!(binary.unwrap(), FileDifference::Binary);
    let huge = read(&test, Compare::LastCommit("huge.txt")).await;
    assert_eq!(huge.unwrap(), FileDifference::TooLarge);
}

/// `-diff` nasconde il contenuto di un file generato. Per un commit vale ciò che c'è scritto nel commit
/// stesso, ma solo dalla 2.41: prima quei file si vedono per intero.
#[tokio::test]
async fn generated_files_are_hidden_as_the_commit_says() {
    let test = TestRepository::with_commit();
    test.write(".gitattributes", "*.lock -diff\n");
    test.write("all.lock", "generated\n");
    test.commit("Generated file");
    test.write(".gitattributes", "");

    let difference = read(&test, Compare::LastCommit("all.lock")).await;

    let is_recent = installed_git().await.version() >= GitVersion::new(2, 41, 0);
    assert_eq!(difference.unwrap() == FileDifference::Binary, is_recent);
}

#[tokio::test]
async fn only_files_of_the_work_tree_are_read() {
    let test = TestRepository::with_commit();
    // Un indirizzo remoto con la password dentro finisce proprio lì.
    let secret = "https://user:password@example.com/x.git";
    test.git(&["remote", "add", "origin", secret]);
    test.git(&["clone", "--quiet", ".", "module"]);
    for path in [
        "missing.txt",
        "module",
        ".git/config",
        ".GIT/config",
        "module/.git/config",
        #[cfg(windows)]
        ".git./config",
        #[cfg(windows)]
        "GIT~1/config",
    ] {
        let read = read(&test, Compare::Untracked(path)).await;
        assert!(
            matches!(read, Err(GitError::MissingFile { .. })),
            "{path}: {read:?}"
        );
    }
}

#[cfg(unix)]
#[tokio::test]
async fn links_are_shown_but_never_followed() {
    let test = TestRepository::with_commit();
    std::fs::write(test.parent().join("secret.txt"), "secret").unwrap();
    std::os::unix::fs::symlink("../secret.txt", test.work_tree().join("link")).unwrap();
    std::os::unix::fs::symlink("..", test.work_tree().join("folder")).unwrap();

    let link = patch(&test, Compare::Untracked("link")).await;
    assert_eq!(link, ["+../secret.txt"]);
    let through_folder = read(&test, Compare::Untracked("folder/secret.txt")).await;
    assert!(through_folder.is_err());
}
