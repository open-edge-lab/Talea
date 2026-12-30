//! Comandi in rete, contro un server che sa anche comportarsi male.

use std::sync::Arc;
use std::time::Duration;

use talea_core::{ErrorCode, OperationError, RepositoryLayout, Transfer, TransferPhase};
use talea_git::{
    ChangingGit, GitError, Network, Questions, check_kept_apart, fetch, read_references,
    read_remotes,
};
use talea_testkit::{GitServer, Mischief, TestRepository};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

use super::changing_git;

/// Un collega ha inviato dei commit che qui mancano.
struct Team {
    server: GitServer,
    test: TestRepository,
    git: ChangingGit,
    layout: RepositoryLayout,
    colleague: TestRepository,
}

impl Team {
    async fn new() -> Self {
        let server = GitServer::start();
        let url = server.create("team.git");
        let test = TestRepository::with_commit();
        test.git(&["remote", "add", "origin", &url]);
        test.git(&["push", "--quiet", "--set-upstream", "origin", "main"]);
        let colleague = TestRepository::unborn();
        colleague.git(&["remote", "add", "origin", &url]);
        colleague.git(&["pull", "--quiet", "origin", "main"]);
        let team = Self {
            git: changing_git(&test).await.0,
            layout: changing_git(&test).await.1,
            server,
            test,
            colleague,
        };
        team.colleague_sends("theirs.txt", "theirs\n");
        team
    }

    fn colleague_sends(&self, name: &str, content: &str) {
        self.colleague.write(name, content);
        self.colleague.commit("Theirs");
        self.colleague.git(&["push", "--quiet", "origin", "main"]);
    }

    async fn fetch(&self) -> Result<(), GitError> {
        let (progress, _) = watch::channel(None);
        let network = self.network(&CancellationToken::new(), progress).await;
        fetch(&self.git, &self.layout, "origin", &network).await
    }

    /// Come fa l'app, che prima di collegarsi guarda quali branch ci sono già: altrimenti sembrerebbero scritti intanto
    /// da qualcun altro. Nessuno risponde alle domande.
    async fn network(
        &self,
        interruption: &CancellationToken,
        progress: watch::Sender<Option<Transfer>>,
    ) -> Network {
        let questions = Questions::Unanswered {
            ssh: None,
            assistant: None,
        };
        let known = check_kept_apart(self.git.reader(), &self.layout).await;
        let network = Network::new(interruption.clone(), progress, questions);
        network.knowing(known.unwrap(), Arc::default())
    }

    /// Ciò che si sa del branch remoto.
    fn known(&self) -> String {
        self.test.git(&["rev-parse", "refs/remotes/origin/main"])
    }

    /// Ciò che un comando fermato a metà potrebbe lasciare.
    fn locks(&self) -> Vec<String> {
        let mut folders = vec![self.test.work_tree().join(".git")];
        let mut locks = Vec::new();
        while let Some(folder) = folders.pop() {
            for entry in folder.read_dir().unwrap().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|end| end == "lock") {
                    locks.push(path.display().to_string());
                }
            }
        }
        locks
    }
}

#[tokio::test]
async fn a_fetch_changes_only_what_is_known_of_the_remote() {
    let team = Team::new().await;
    team.test.write("README.md", "mine\n");
    team.test.write(".git/FETCH_HEAD", "from the terminal\n");
    // L'utente sta creando un commit: il suo stage è occupato.
    team.test.write(".git/index.lock", "");
    team.fetch().await.unwrap();
    std::fs::remove_file(team.test.work_tree().join(".git/index.lock")).unwrap();
    let theirs = team.colleague.git(&["rev-parse", "HEAD"]);
    assert_eq!(team.known(), theirs);
    assert_ne!(team.test.git(&["rev-parse", "HEAD"]), theirs);
    assert_eq!(team.test.read("README.md").unwrap(), b"mine\n");
    let left = team.test.read(".git/FETCH_HEAD").unwrap();
    assert_eq!(left, b"from the terminal\n");
    let remotes = read_remotes(team.git.reader(), &team.layout).await.unwrap();
    let current = remotes.current().unwrap();
    assert_eq!(current.url, team.server.url("team.git"));
}

#[tokio::test]
async fn a_failed_fetch_changes_nothing_and_says_why() {
    let team = Team::new().await;
    let before = team.known();
    for (mischief, code) in [
        (Mischief::FallsAfter(60), ErrorCode::RemoteUnreachable),
        (Mischief::FallsBeforeAnswering, ErrorCode::RemoteUnreachable),
        (Mischief::Refuses(500), ErrorCode::RemoteUnreachable),
        (Mischief::Refuses(403), ErrorCode::AccessDenied),
        (Mischief::Refuses(404), ErrorCode::RemoteNotFound),
    ] {
        team.server.misbehave(mischief.clone());
        let error = OperationError::from(team.fetch().await.unwrap_err());
        assert_eq!(error.code, code, "{mischief:?}: {}", error.detail);
        assert_eq!(team.known(), before, "{mischief:?}");
        assert_eq!(team.locks(), Vec::<String>::new(), "{mischief:?}");
    }
    team.server.misbehave(Mischief::None);
    team.server.require_account("me", "secret");
    let error = OperationError::from(team.fetch().await.unwrap_err());
    assert_eq!(error.code, ErrorCode::AccessDenied, "{}", error.detail);
}

/// Un collega ha eliminato il branch `a`, e ne ha creato uno che si chiama `a/b`.
#[tokio::test]
async fn a_branch_can_take_the_place_of_a_deleted_one() {
    for is_packed in [false, true] {
        let team = Team::new().await;
        let names = ["main:a", "main:gone"];
        team.colleague
            .git(&[&["push", "--quiet", "origin"], &names[..]].concat());
        team.fetch().await.unwrap();
        if is_packed {
            // Come dopo un clone. Allora git non dice più perché non è riuscito.
            team.test.git(&["pack-refs", "--all"]);
        }
        team.colleague
            .git(&["push", "--quiet", "origin", "--delete", "a", "gone"]);
        team.colleague
            .git(&["push", "--quiet", "origin", "main:a/b"]);
        if is_packed {
            have_many_branches(&team);
        }
        team.fetch().await.unwrap();
        // Dalla 2.48 git aggiunge da sé `origin/HEAD`, che è solo un altro nome del branch principale.
        let references = read_references(team.git.reader(), &team.layout).await;
        let known = references.unwrap().remote_branches.into_iter();
        let known = known.map(|branch| branch.name);
        let known: Vec<_> = known.filter(|name| !name.starts_with("many/")).collect();
        // L'altro nel remoto non c'è più, ma non è d'intralcio: può essere l'ultima traccia dei suoi commit.
        assert_eq!(known, ["a/b", "gone", "main"], "packed: {is_packed}");
    }
}

/// Tanti che il loro elenco non sta nei 64 KiB che di solito si conservano. Nell'elenco `a/b` viene prima.
fn have_many_branches(team: &Team) {
    let commit = team.colleague.git(&["rev-parse", "HEAD"]);
    let file = team.server.repository("team.git").join("packed-refs");
    let header = "# pack-refs with: peeled fully-peeled sorted \n".to_owned();
    let names = (0..1500).map(|number| format!("{commit} refs/heads/many/{number:04}\n"));
    let content: String = [header].into_iter().chain(names).collect();
    std::fs::write(file, content).unwrap();
}

#[tokio::test]
async fn a_slow_fetch_is_followed_and_can_be_stopped() {
    let team = Team::new().await;
    // Numeri che non si comprimono: se no passerebbero in un attimo.
    let noise = (0..60_000_u32).map(|number| number.wrapping_mul(2_654_435_761).to_string());
    let noise = noise.collect::<Vec<_>>().join("\n");
    team.colleague_sends("large.txt", &noise);
    let before = team.known();
    team.server.misbehave(Mischief::IsSlow {
        bytes: 4000,
        pause: Duration::from_millis(100),
    });
    let interruption = CancellationToken::new();
    let (progress, mut seen) = watch::channel(None);
    let network = team.network(&interruption, progress).await;
    let fetching = fetch(&team.git, &team.layout, "origin", &network);
    let stopping = async {
        let is_moving = |transfer: &Option<Transfer>| {
            transfer.is_some_and(|transfer| {
                transfer.phase == TransferPhase::Moving
                    && transfer.percent.is_some_and(|percent| percent > 0)
            })
        };
        let started = tokio::time::timeout(Duration::from_secs(30), seen.wait_for(is_moving));
        started.await.expect("no progress was seen").unwrap();
        interruption.cancel();
    };
    let (outcome, ()) = tokio::join!(fetching, stopping);
    assert!(matches!(outcome, Err(GitError::Interrupted { .. })));
    assert_eq!(team.known(), before);
    assert_eq!(team.locks(), Vec::<String>::new());
    team.server.misbehave(Mischief::None);
    team.fetch().await.unwrap();
    assert_ne!(team.known(), before);
}

/// Senza un tempo limite: chi aspetta può sempre fermarlo.
#[tokio::test]
async fn a_server_that_never_answers_can_be_left() {
    let team = Team::new().await;
    team.server.misbehave(Mischief::Hangs);
    let interruption = CancellationToken::new();
    let (progress, _) = watch::channel(None);
    let network = team.network(&interruption, progress).await;
    let stopping = async {
        while !team
            .server
            .requests()
            .last()
            .is_some_and(|line| line.starts_with("GET"))
        {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        interruption.cancel();
    };
    let fetching = fetch(&team.git, &team.layout, "origin", &network);
    let (outcome, ()) = tokio::join!(fetching, stopping);
    assert!(matches!(outcome, Err(GitError::Interrupted { .. })));
}
