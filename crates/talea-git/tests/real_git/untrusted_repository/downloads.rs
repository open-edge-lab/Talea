//! Programmi che si avviano per scaricare gli oggetti di un clone parziale.

use talea_git::{discover_repository, read_status};

use super::Trap;
use crate::installed_git;

#[tokio::test]
async fn program_of_a_local_remote_is_not_started() {
    let trap = Trap::new();
    let program = trap.command("exit 1");
    assert_download_is_harmless(
        &trap,
        &[
            ("remote.origin.url", "."),
            ("remote.origin.uploadpack", &program),
        ],
    )
    .await;
}

/// Per l'indirizzo `nome::altro` git avvia `git remote-nome`, che può essere un alias del
/// repository. Permettere un solo protocollo dal nome fisso, qui `none`, non basta.
#[tokio::test]
async fn protocol_invented_by_the_repository_is_not_started() {
    let trap = Trap::new();
    let alias = format!("!{}", trap.command("exit 1"));
    assert_download_is_harmless(
        &trap,
        &[
            ("remote.origin.url", "none::anywhere"),
            ("alias.remote-none", &alias),
        ],
    )
    .await;
}

/// Anche un elenco vuoto di protocolli permessi ne ammette uno: quello senza nome.
#[tokio::test]
async fn protocol_without_a_name_is_not_started() {
    let trap = Trap::new();
    let alias = format!("!{}", trap.command("exit 1"));
    assert_download_is_harmless(
        &trap,
        &[
            ("remote.origin.url", "::anywhere"),
            ("alias.remote-", &alias),
        ],
    )
    .await;
}

/// Un clone parziale scarica da solo gli oggetti mancanti, avviando i programmi indicati
/// nella sua configurazione.
async fn assert_download_is_harmless(trap: &Trap, remote: &[(&str, &str)]) {
    let content = "a line that makes the two files similar enough\n".repeat(20);
    trap.test.write("before.txt", &content);
    trap.test.commit("File to rename");
    let blob = trap.test.git(&["rev-parse", "HEAD:before.txt"]);
    trap.test.git(&["mv", "before.txt", "after.txt"]);
    trap.test.write("after.txt", &format!("{content}changed\n"));
    trap.test.git(&["add", "after.txt"]);
    let objects = trap.test.work_tree().join(".git/objects");
    std::fs::remove_file(objects.join(&blob[..2]).join(&blob[2..])).unwrap();
    let partial_clone = [
        ("core.repositoryFormatVersion", "1"),
        ("extensions.partialClone", "origin"),
        ("remote.origin.promisor", "true"),
    ];
    for (key, value) in partial_clone.iter().chain(remote) {
        trap.test.git(&["config", key, value]);
    }

    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    // Chi si fida dei filtri non ha detto nulla sulla rete.
    for git in [git.running_filters(), git] {
        // Senza l'oggetto il confronto può fallire: conta solo che nessun programma sia partito.
        let _ = read_status(&git, &repository).await;
        assert!(
            !trap.marker.exists(),
            "reading the repository started its program"
        );
    }

    trap.test.git_expecting_failure(&["status", "--porcelain"]);
    assert!(trap.marker.exists(), "the trap itself does not work");
}
