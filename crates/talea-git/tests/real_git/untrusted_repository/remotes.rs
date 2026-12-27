//! Guardare da dove si riceve non avvia nulla: né ciò che è configurato per il remoto, né chi custodisce le password.

use talea_core::{CommitId, PullWay};
use talea_git::{
    AccountPlace, Keychains, discover_repository, read_followed, read_pull_settings, read_received,
    read_remotes, read_silent_ssh,
};

use super::super::installed_git;
use super::before_changes::trap_in_every_setting;

/// Che cosa c'è da ricevere lo si guarda di continuo, anche in un repository appena scaricato.
#[tokio::test]
async fn nothing_is_started_while_looking_at_the_remotes() {
    let trap = trap_in_every_setting();
    let run = |arguments: &[&str]| trap.test.git(arguments);
    run(&["config", "remote.origin.url", "../elsewhere"]);
    run(&[
        "config",
        "remote.origin.fetch",
        "+refs/heads/*:refs/remotes/origin/*",
    ]);
    run(&["config", "remote.origin.uploadpack", &trap.command("true")]);
    run(&["config", "credential.helper", &trap.command("!true")]);
    run(&["config", "core.sshCommand", &trap.command("ssh")]);
    run(&["config", "core.askPass", &trap.command("true")]);
    run(&["config", "branch.main.remote", "origin"]);
    run(&["config", "branch.main.merge", "refs/heads/main"]);
    // Il remoto è stato riscritto: ciò che c'era prima lo ricorda solo git.
    let first = run(&["rev-list", "--max-parents=0", "main"]);
    let tracking = "refs/remotes/origin/main";
    run(&["update-ref", "--create-reflog", tracking, "main"]);
    run(&["update-ref", "--create-reflog", tracking, "topic"]);
    if trap.marker.exists() {
        std::fs::remove_file(&trap.marker).unwrap();
    }
    let git = installed_git().await;
    let repository = discover_repository(&git, trap.test.work_tree())
        .await
        .unwrap();
    let topic = CommitId::parse(&run(&["rev-parse", "topic"])).unwrap();
    let remotes = read_remotes(&git, &repository).await.unwrap();
    assert_eq!(remotes.current().unwrap().name, "origin");
    let followed = read_followed(&git, &repository, "main").await.unwrap();
    assert_eq!(followed.unwrap().tracking.full_name(), tracking);
    let settings = read_pull_settings(&git, &repository, "main").await.unwrap();
    assert_eq!(settings.way, PullWay::Merge);
    let received = read_received(&git, &repository, tracking, topic)
        .await
        .unwrap();
    assert!(received.new > 0, "{received:?} from {first}");
    assert!(received.rewritten.is_some(), "{received:?}");
    let place = AccountPlace::new("https", "example.com", None).unwrap();
    let keychains = Keychains::read(&git, &repository).await.unwrap();
    assert!(keychains.include(&place));
    read_silent_ssh(&git, &repository).await.unwrap();
    assert!(!trap.marker.exists(), "reading started a program");
}
