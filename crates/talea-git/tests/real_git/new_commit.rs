//! Creazione e modifica di un commit, con hook, firme e identità.

use talea_core::{CommitMessage, Head, Identity, IdentityScope, KnownIdentity, WrittenIdentity};
use talea_git::{
    CommitAnswer, GitError, amend_commit, create_commit, move_head, read_head, read_identity,
    save_identity, stage_files,
};
use talea_testkit::TestRepository;
use tokio_util::sync::CancellationToken;

use super::stage::chosen;
use super::{Workshop, write_hook};

impl Workshop {
    async fn with_a_staged_change() -> Self {
        let test = TestRepository::with_commit();
        test.write("README.md", "changed\n");
        test.git(&["add", "--all"]);
        Self::new(test).await
    }

    async fn commit(&self, message: &str) -> Result<CommitAnswer, GitError> {
        let message = CommitMessage::parse(message).unwrap();
        let never = CancellationToken::new();
        create_commit(&self.git, &self.layout, &message, &never).await
    }

    async fn head(&self) -> Head {
        read_head(self.git.reader(), &self.layout).await.unwrap()
    }
}

#[tokio::test]
async fn message_is_recorded_as_it_is_written() {
    let workshop = Workshop::with_a_staged_change().await;
    let message = "Però 🌱\n\n# not a comment\n  - indented\n";

    assert_eq!(
        workshop.commit(message).await.unwrap(),
        CommitAnswer::Created
    );

    let recorded = workshop.test.git(&["log", "-1", "--format=%an <%ae>%n%B"]);
    assert_eq!(
        recorded,
        format!("Test User <test@example.com>\n{}", message.trim_end())
    );
    let nothing = workshop.commit("Again").await.unwrap();
    assert_eq!(nothing, CommitAnswer::NothingStaged);
}

#[tokio::test]
async fn commits_are_undone_down_to_the_first() {
    let test = TestRepository::unborn();
    test.write("a.txt", "a\n");
    let workshop = Workshop::new(test).await;
    let unborn = workshop.head().await;
    assert_eq!(
        unborn,
        Head::Unborn {
            name: "main".to_owned()
        }
    );
    let files = chosen(&["a.txt"]);
    stage_files(&workshop.git, &workshop.layout, &files)
        .await
        .unwrap();
    workshop.commit("First").await.unwrap();
    let first = workshop.head().await;

    let message = CommitMessage::parse("Better first").unwrap();
    let never = CancellationToken::new();
    let amended = amend_commit(&workshop.git, &workshop.layout, &message, &never).await;
    assert_eq!(amended.unwrap(), CommitAnswer::Created);
    let better = workshop.head().await;
    assert_eq!(workshop.test.git(&["rev-list", "--count", "HEAD"]), "1");

    // Non si torna indietro da dove non si è più.
    let wrong = move_head(&workshop.git, &workshop.layout, &first, None).await;
    assert!(matches!(wrong, Err(GitError::Outdated { .. })));
    assert_eq!(workshop.head().await, better);

    move_head(&workshop.git, &workshop.layout, &better, first.commit())
        .await
        .unwrap();
    assert_eq!(workshop.head().await, first);
    move_head(&workshop.git, &workshop.layout, &first, None)
        .await
        .unwrap();
    assert_eq!(workshop.head().await, unborn);
    // Ciò che era nel commit è di nuovo in stage.
    assert_eq!(workshop.status().await.staged.len(), 1);
}

#[tokio::test]
async fn a_hook_can_refuse_and_its_reason_is_reported() {
    let workshop = Workshop::with_a_staged_change().await;
    let before = workshop.head().await;
    write_hook(
        &workshop.test,
        "pre-commit",
        "echo '3 errors'; echo 'nothing to commit' ; exit 1",
    );
    let refused = CommitAnswer::Refused {
        output: "3 errors\nnothing to commit".to_owned(),
    };
    assert_eq!(workshop.commit("Refused").await.unwrap(), refused);
    assert_eq!(workshop.head().await, before);
    assert_eq!(workshop.status().await.staged.len(), 1);

    // Un hook può anche completare lo stage: ciò che aggiunge entra nel commit.
    write_hook(
        &workshop.test,
        "pre-commit",
        "echo formatted > README.md && git add README.md",
    );
    workshop.commit("Formatted").await.unwrap();
    let recorded = workshop.test.git(&["show", "HEAD:README.md"]);
    assert_eq!(recorded, "formatted");
    assert_eq!(workshop.status().await.unstaged, []);
}

/// Un hook deve trovarsi come se git fosse partito dal terminale: con `GIT_DIR` impostata, i comandi che
/// lancia in altri repository lavorerebbero su questo.
#[tokio::test]
async fn hooks_see_the_environment_of_the_terminal() {
    let workshop = Workshop::with_a_staged_change().await;
    let seen = workshop.test.parent().join("seen");
    let target = seen.to_string_lossy().replace('\\', "/");
    let variables = "$GIT_DIR|$GIT_WORK_TREE|$GIT_COMMON_DIR|$GIT_LITERAL_PATHSPECS|$LC_ALL";
    let script = format!("{{ echo \"{variables}\"; git --version; }} > '{target}'");
    write_hook(&workshop.test, "pre-commit", &script);

    workshop.commit("Hooked").await.unwrap();

    let seen = std::fs::read_to_string(seen).unwrap();
    let (environment, version) = seen.split_once('\n').unwrap();
    let language = std::env::var("LC_ALL").unwrap_or_default();
    assert_eq!(environment, format!("||||{language}"));
    let expected = workshop.git.reader().version().to_string();
    assert!(version.contains(&expected), "{version}");
}

#[tokio::test]
async fn a_slow_hook_can_be_interrupted_without_leaving_traces() {
    let workshop = Workshop::with_a_staged_change().await;
    let before = workshop.head().await;
    write_hook(&workshop.test, "pre-commit", "touch ../started; sleep 20");
    let message = CommitMessage::parse("Slow").unwrap();
    let interruption = CancellationToken::new();

    let interrupt = async {
        workshop.test.wait_for("started").await;
        interruption.cancel();
    };
    let commit = create_commit(&workshop.git, &workshop.layout, &message, &interruption);
    let (interrupted, ()) = tokio::join!(commit, interrupt);

    assert!(matches!(interrupted, Err(GitError::Interrupted { .. })));
    assert_eq!(workshop.head().await, before);
    assert_eq!(workshop.status().await.staged.len(), 1);
    std::fs::remove_file(workshop.test.work_tree().join(".git/hooks/pre-commit")).unwrap();
    assert_eq!(
        workshop.commit("Quick").await.unwrap(),
        CommitAnswer::Created
    );
}

#[tokio::test]
async fn unknown_authors_are_asked_who_they_are() {
    let workshop = Workshop::with_a_staged_change().await;
    std::fs::write(workshop.test.global_config(), "").unwrap();
    let refused = workshop.commit("Anonymous").await;
    assert!(
        matches!(refused, Err(GitError::IdentityUnknown)),
        "{refused:?}"
    );

    let (name, email) = ("Zoë Test".to_owned(), "zoe@example.com".to_owned());
    let written = WrittenIdentity {
        name: name.clone(),
        email: email.clone(),
    };
    let chosen = Identity::try_from(written).unwrap();
    let identity = KnownIdentity {
        name: Some(name),
        email: Some(email),
    };
    let known = async || read_identity(workshop.git.reader(), &workshop.layout).await;
    for scope in [IdentityScope::Everywhere, IdentityScope::OnlyHere] {
        save_identity(&workshop.git, &workshop.layout, &chosen, scope)
            .await
            .unwrap();
        assert_eq!(known().await.unwrap(), identity);
        std::fs::write(workshop.test.global_config(), "").unwrap();
    }
    workshop.commit("Signed").await.unwrap();
    let author = workshop.test.git(&["log", "-1", "--format=%an <%ae>"]);
    assert_eq!(author, "Zoë Test <zoe@example.com>");
}

#[tokio::test]
async fn a_failed_signature_is_told_apart() {
    let workshop = Workshop::with_a_staged_change().await;
    workshop.test.git(&["config", "commit.gpgsign", "true"]);
    workshop.test.git(&["config", "gpg.program", "missing-gpg"]);

    let refused = workshop.commit("Signed").await;

    assert!(
        matches!(refused, Err(GitError::SigningFailed { .. })),
        "{refused:?}"
    );
}
