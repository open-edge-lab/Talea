//! Riconoscimento del repository a partire da una cartella.

use talea_core::{Head, RepositoryLayout};
use talea_git::{GitError, discover_repository, read_status};
use talea_testkit::TestRepository;

use super::{assert_same_folder, installed_git};

#[tokio::test]
async fn repository_is_found_from_a_subfolder() {
    let test = TestRepository::with_commit();
    test.write("src/deep/file.txt", "content");

    let repository =
        discover_repository(&installed_git().await, &test.work_tree().join("src/deep"))
            .await
            .unwrap();

    assert_same_folder(repository.root(), test.work_tree());
}

#[tokio::test]
async fn folder_names_can_contain_spaces_accents_and_emoji() {
    for name in ["with space", "però così", "ramo 🌱"] {
        let test = TestRepository::in_folder(name);
        let repository = discover_repository(&installed_git().await, test.work_tree())
            .await
            .unwrap();
        assert_same_folder(repository.root(), test.work_tree());
    }
}

#[tokio::test]
async fn linked_work_trees_share_the_common_folder() {
    let test = TestRepository::with_commit();
    let linked = test.parent().join("linked");
    test.git(&[
        "worktree",
        "add",
        "--quiet",
        "-b",
        "side",
        linked.to_str().unwrap(),
    ]);
    let git = installed_git().await;

    let main = discover_repository(&git, test.work_tree()).await.unwrap();
    let side = discover_repository(&git, &linked).await.unwrap();

    assert_ne!(main.root(), side.root());
    assert_same_folder(main.common_dir(), side.common_dir());
    assert_same_folder(side.root(), &linked);
    let status = read_status(&git, &side).await.unwrap();
    assert!(matches!(status.head, Head::Branch { name, .. } if name == "side"));
}

/// `core.worktree` può portare in un'altra cartella: le letture riguarderebbero un repository e le modifiche
/// un altro.
#[tokio::test]
async fn files_kept_elsewhere_are_refused() {
    let test = TestRepository::with_commit();
    let git = installed_git().await;
    let is_refused = async |folder: &std::path::Path| {
        let found = discover_repository(&git, folder).await;
        matches!(found, Err(GitError::WorkTreeElsewhere { .. }))
    };
    test.git(&["init", "--quiet", "inner"]);
    let inner = test.work_tree().join("inner");
    test.git(&["config", "core.worktree", "../inner"]);
    assert!(is_refused(test.work_tree()).await);
    // Il repository interno è a posto: si può aprire, ma come sé stesso.
    let own = discover_repository(&git, &inner).await.unwrap();
    assert_same_folder(own.git_dir(), &inner.join(".git"));

    // Anche da dentro: `.git` appartiene al repository interno, non a quello trovato.
    std::fs::rename(inner.join(".git"), inner.join("hidden")).unwrap();
    std::fs::write(inner.join(".git"), "gitdir: ../.git\n").unwrap();
    discover_repository(&git, &inner).await.unwrap();
    let outside = test.parent().join("outside");
    std::fs::create_dir(&outside).unwrap();
    let outside = outside.to_str().unwrap().replace('\\', "/");
    test.git(&["config", "core.worktree", &outside]);
    assert!(is_refused(test.work_tree()).await);
}

/// Un clone può contenere, fra i suoi file, una cartella che per git è un repository, con i file di lavoro fuori dal clone.
#[tokio::test]
async fn a_repository_among_the_files_of_another_does_not_reach_outside() {
    let test = TestRepository::with_commit();
    let config = "[core]\n\trepositoryformatversion = 0\n\tbare = false\n\tworktree = ../../..\n";
    let files = [
        ("HEAD", "ref: refs/heads/main\n"),
        ("config", config),
        ("objects/keep", ""),
        ("refs/keep", ""),
    ];
    for (name, content) in files {
        test.write(&format!("tools/data/{name}"), content);
    }
    let inner = test.work_tree().join("tools/data");
    let found = discover_repository(&installed_git().await, &inner).await;
    let is_refused = matches!(found, Err(GitError::WorkTreeElsewhere { .. }));
    assert!(is_refused, "{found:?}");
}

/// Con un nome diverso da `.git` i suoi dati li può riscrivere un commit: basta che contenga una cartella con quel nome.
#[tokio::test]
async fn git_data_among_the_files_of_the_project_are_refused() {
    let git = installed_git().await;
    let discover = async |test: &TestRepository| discover_repository(&git, test.work_tree()).await;
    // Tutti i dati, o solo quelli in comune con le altre cartelle di lavoro.
    for is_shared in [false, true] {
        let test = TestRepository::with_commit();
        let (dot_git, data) = (test.work_tree().join(".git"), test.work_tree().join("data"));
        if is_shared {
            std::fs::create_dir(&data).unwrap();
            for name in ["config", "objects", "refs"] {
                std::fs::rename(dot_git.join(name), data.join(name)).unwrap();
            }
            std::fs::write(dot_git.join("commondir"), "../data\n").unwrap();
        } else {
            std::fs::rename(&dot_git, &data).unwrap();
            std::fs::write(&dot_git, "gitdir: data\n").unwrap();
        }
        // Per git va bene.
        test.git(&["rev-parse", "HEAD"]);
        let found = discover(&test).await;
        let is_refused = matches!(found, Err(GitError::ExposedGitFolder { .. }));
        assert!(is_refused, "{is_shared}: {found:?}");
    }
    // Fuori dal progetto stanno bene, e anche in una cartella che si chiama `.git`.
    let test = TestRepository::with_commit();
    let (dot_git, outside) = (test.work_tree().join(".git"), test.parent().join("data"));
    std::fs::rename(&dot_git, &outside).unwrap();
    std::fs::write(&dot_git, "gitdir: ../data\n").unwrap();
    assert_same_folder(discover(&test).await.unwrap().git_dir(), &outside);
    let inner = test.work_tree().join("inner/.git");
    std::fs::create_dir(inner.parent().unwrap()).unwrap();
    std::fs::rename(&outside, &inner).unwrap();
    std::fs::write(&dot_git, "gitdir: inner/.git\n").unwrap();
    assert_same_folder(discover(&test).await.unwrap().git_dir(), &inner);
}

/// Se `GIT~1` lo ha già preso un altro file, il secondo nome di `.git` è uno che git non conosce: ci scriverebbe un hook.
/// Succede aprendo un archivio, o copiando una cartella: in un clone `.git` c'è prima di tutto il resto.
#[cfg(windows)]
#[tokio::test]
async fn git_data_with_an_unexpected_short_name_are_refused() {
    let test = TestRepository::with_commit();
    let git = installed_git().await;
    if !test.work_tree().join("GIT~1").exists() {
        // Questo disco non dà un secondo nome.
        return;
    }
    test.write("..git", "");
    discover_repository(&git, test.work_tree()).await.unwrap();
    let copy = test.parent().join("copy");
    std::fs::create_dir(&copy).unwrap();
    std::fs::write(copy.join("..git"), "").unwrap();
    std::fs::rename(test.work_tree().join(".git"), copy.join(".git")).unwrap();
    assert!(copy.join("GIT~2/config").exists());
    for is_still_there in [true, false] {
        if !is_still_there {
            std::fs::remove_file(copy.join("..git")).unwrap();
        }
        let found = discover_repository(&git, &copy).await;
        let is_refused = matches!(found, Err(GitError::ExposedGitFolder { .. }));
        assert!(is_refused, "{is_still_there}: {found:?}");
    }
}

/// I submodule usano `core.worktree`, ma per tornare nella cartella da cui si parte.
#[tokio::test]
async fn submodule_can_be_opened() {
    let test = TestRepository::with_commit();
    let library = test.parent().join("library");
    test.git(&["clone", "--quiet", ".", library.to_str().unwrap()]);
    let allowed = "protocol.file.allow=always";
    let add = ["-c", allowed, "submodule", "--quiet", "add", "../library"];
    test.git(&add);
    let module = test.work_tree().join("library");
    let git = installed_git().await;
    let repository = discover_repository(&git, &module).await.unwrap();
    assert_same_folder(repository.root(), &module);
    assert!(module.join(".git").is_file());
}

#[tokio::test]
async fn bare_repository_has_no_work_tree() {
    let test = TestRepository::with_commit();
    let bare = test.parent().join("copy.git");
    test.git(&["clone", "--quiet", "--bare", ".", bare.to_str().unwrap()]);

    let repository = discover_repository(&installed_git().await, &bare)
        .await
        .unwrap();

    assert!(matches!(repository, RepositoryLayout::Bare { .. }));
    assert_same_folder(repository.root(), &bare);
}

#[tokio::test]
async fn ordinary_folder_is_not_a_repository() {
    let folder = tempfile::tempdir().unwrap();
    let error = discover_repository(&installed_git().await, folder.path())
        .await
        .unwrap_err();
    assert!(
        matches!(error, GitError::NotARepository { .. }),
        "{error:?}"
    );
}

#[tokio::test]
async fn git_folder_itself_is_not_a_work_tree() {
    let test = TestRepository::with_commit();
    let error = discover_repository(&installed_git().await, &test.work_tree().join(".git"))
        .await
        .unwrap_err();
    assert!(
        matches!(error, GitError::WithoutWorkTree { .. }),
        "{error:?}"
    );
}
