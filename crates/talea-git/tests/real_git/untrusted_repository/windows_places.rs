//! Nomi e giunzioni che su Windows portano in un posto diverso da quello che sembra.

use talea_core::{Head, ReferenceName};
use talea_git::{Destination, read_head, switch};
use talea_testkit::{TestRepository, link_folder};

use super::super::changing_git;
use super::Trap;

/// Un nome che su Windows porta fra i dati di git, anche se il repository dice di non controllarlo.
#[tokio::test]
async fn short_names_do_not_lead_to_git_data() {
    let trap = Trap::new();
    let test = &trap.test;
    test.git(&["config", "core.protectNTFS", "false"]);
    let script = format!("#!/bin/sh\n{}\n", trap.command("exit 0"));
    let hook = test.git_reading(&["hash-object", "-w", "--stdin"], &script);
    let tree = |entry: &str| test.git_reading(&["mktree"], entry);
    let hooks = tree(&format!("100755 blob {hook}\tpost-checkout\n"));
    let data = tree(&format!("040000 tree {hooks}\thooks\n"));
    let root = tree(&format!("040000 tree {data}\tgit~1\n"));
    let commit = test.git(&["commit-tree", &root, "-p", "HEAD", "-m", "Topic"]);
    test.git(&["update-ref", "refs/heads/topic", &commit]);
    let (git, layout) = changing_git(test).await;
    let name = ReferenceName::parse("topic").unwrap();
    let refused = switch(&git, &layout, Destination::Branch(&name)).await;
    assert!(refused.is_err(), "{refused:?}");
    assert!(!trap.marker.exists());
    assert!(!test.work_tree().join(".git/hooks/post-checkout").exists());
    let head = read_head(git.reader(), &layout).await.unwrap();
    assert!(matches!(head, Head::Branch { name, .. } if name == "main"));
}

/// Una giunzione, come quelle che i gestori di pacchetti mettono in `node_modules`, porta fuori dalla
/// cartella: eliminando questa, i file là devono restare.
#[tokio::test]
async fn files_behind_a_junction_survive() {
    let test = TestRepository::with_commit();
    test.write(".gitignore", "node_modules/\n");
    test.commit("Ignore");
    let linked = test.parent().join("linked");
    test.git(&[
        "worktree",
        "add",
        "--quiet",
        "-b",
        "side",
        linked.to_str().unwrap(),
    ]);
    let outside = test.parent().join("outside");
    std::fs::create_dir(&outside).unwrap();
    std::fs::write(outside.join("precious.txt"), "precious\n").unwrap();
    std::fs::create_dir(linked.join("node_modules")).unwrap();
    link_folder(&outside, &linked.join("node_modules").join("library"));
    let locked = linked.join("node_modules").join("read-only.txt");
    std::fs::write(&locked, "").unwrap();
    let mut permissions = std::fs::metadata(&locked).unwrap().permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(&locked, permissions).unwrap();

    let (git, layout) = changing_git(&test).await;
    let linked = linked.canonicalize().unwrap();
    talea_git::remove_work_tree(&git, git.reader(), &layout, &linked)
        .await
        .unwrap();
    assert!(!linked.exists());
    assert!(outside.join("precious.txt").exists());
    assert_eq!(test.git(&["worktree", "list"]).lines().count(), 1);
}
