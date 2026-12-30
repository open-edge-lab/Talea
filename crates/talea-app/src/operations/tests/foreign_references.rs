//! Un repository preparato da altri può far coincidere i branch di un remoto con quelli dell'utente: collegandosi si
//! perderebbero dei commit mai inviati.

use serde_json::json;
use talea_core::ErrorCode;
use talea_testkit::{TestRepository, link_folder};

use super::team::Team;

/// `topic` ha un commit che nel remoto non c'è.
async fn with_an_unsent_commit() -> Team {
    let test = TestRepository::with_commit();
    test.git(&["branch", "topic"]);
    let team = Team::sharing(test).await;
    let test = &team.bench.test;
    test.git(&["push", "--quiet", "origin", "topic"]);
    test.git(&["switch", "--quiet", "topic"]);
    test.write("mine.txt", "mine\n");
    test.commit("Mine");
    test.git(&["switch", "--quiet", "main"]);
    team
}

async fn nothing_changes(team: &Team) {
    let bench = &team.bench;
    let branches = || {
        let format = "--format=%(refname) %(objectname)";
        bench.test.git(&["for-each-ref", format, "refs/heads"])
    };
    let before = branches();
    for (operation, input) in [
        (
            "remote.fetch",
            json!({ "remote": null, "isAutomatic": false }),
        ),
        ("pull.merge", json!({})),
        ("push.branch", json!({ "withTags": false })),
        ("remote.remove", json!({ "name": "origin" })),
        (
            "remote.rename",
            json!({ "name": "origin", "newName": "team" }),
        ),
    ] {
        let refused = bench.try_call(operation, input).await;
        let expected = Err(ErrorCode::RemoteBranchesElsewhere);
        assert_eq!(refused, expected, "{operation}");
        assert_eq!(branches(), before, "{operation}");
    }
}

#[tokio::test]
async fn a_remote_branch_that_is_another_name_of_mine() {
    let team = with_an_unsent_commit().await;
    let name = "refs/remotes/origin/topic";
    let test = &team.bench.test;
    test.git(&["symbolic-ref", name, "refs/heads/topic"]);
    nothing_changes(&team).await;
    // Come `origin/HEAD`, invece, è normale.
    test.git(&["symbolic-ref", "--delete", name]);
    let head = "refs/remotes/origin/HEAD";
    test.git(&["symbolic-ref", head, "refs/remotes/origin/main"]);
    team.fetch().await;
}

#[tokio::test]
async fn a_folder_of_remote_branches_that_leads_to_mine() {
    let team = with_an_unsent_commit().await;
    let references = team.bench.test.work_tree().join(".git/refs");
    let place = references.join("remotes/origin");
    std::fs::remove_dir_all(&place).unwrap();
    link_folder(&references.join("heads"), &place);
    nothing_changes(&team).await;
}

#[tokio::test]
async fn a_branch_of_mine_that_is_another_name_of_a_remote_one() {
    let team = with_an_unsent_commit().await;
    let test = &team.bench.test;
    let name = "refs/heads/topic";
    test.git(&["update-ref", "-d", name]);
    test.git(&["symbolic-ref", name, "refs/remotes/origin/topic"]);
    test.git(&["switch", "--quiet", "topic"]);
    test.write("mine.txt", "mine\n");
    test.commit("Mine");
    test.git(&["switch", "--quiet", "main"]);
    nothing_changes(&team).await;
    // Un altro nome di un mio branch invece va bene.
    test.git(&["symbolic-ref", name, "refs/heads/main"]);
    team.fetch().await;
}

/// `repo`, con cui si scarica Android, tiene fra i remoti un altro nome della versione scelta, che può essere un tag.
/// Lì git non scrive, a meno che una regola non lo dica.
#[tokio::test]
async fn a_name_that_no_remote_writes_is_left_alone() {
    let team = with_an_unsent_commit().await;
    let test = &team.bench.test;
    test.git(&["tag", "v1"]);
    test.git(&["symbolic-ref", "refs/remotes/m/v1", "refs/tags/v1"]);
    team.fetch().await;
    test.git(&["symbolic-ref", "refs/remotes/m/topic", "refs/heads/topic"]);
    let rule = "+refs/heads/*:refs/remotes/m/*";
    test.git(&["config", "--add", "remote.origin.fetch", rule]);
    team.bench.trust().await;
    nothing_changes(&team).await;
}

#[tokio::test]
async fn a_folder_of_my_branches_that_leads_to_remote_ones() {
    let team = with_an_unsent_commit().await;
    let references = team.bench.test.work_tree().join(".git/refs");
    let place = references.join("heads");
    std::fs::remove_dir_all(&place).unwrap();
    link_folder(&references.join("remotes/origin"), &place);
    nothing_changes(&team).await;
}

/// I commit creati così finirebbero fra quelli del remoto, e il primo fetch li toglierebbe.
#[tokio::test]
async fn a_current_branch_that_is_a_remote_one() {
    let team = with_an_unsent_commit().await;
    let bench = &team.bench;
    let head = bench.test.work_tree().join(".git/HEAD");
    std::fs::write(head, "ref: refs/remotes/origin/main\n").unwrap();
    let input = json!({ "remote": "origin", "isAutomatic": false });
    let refused = bench.try_call("remote.fetch", input).await;
    assert_eq!(refused, Err(ErrorCode::RemoteBranchesElsewhere));
}
