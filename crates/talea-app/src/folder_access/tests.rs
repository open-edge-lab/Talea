use std::path::{Path, PathBuf};

use talea_core::ErrorCode;

use super::{FolderAccess, is_within};

#[test]
fn only_the_root_and_its_content_are_inside() {
    let root = Path::new("/home/me/projects");
    for inside in ["/home/me/projects", "/home/me/projects/talea/src"] {
        assert!(is_within(Path::new(inside), root), "{inside}");
    }
    for outside in [
        "/home/me",
        "/home/me/projects-old",
        "/home/me/projects/../secret",
        "/etc",
    ] {
        assert!(!is_within(Path::new(outside), root), "{outside}");
    }
}

#[cfg(windows)]
#[test]
fn letter_case_does_not_matter_on_windows() {
    assert!(is_within(
        Path::new(r"d:\PROJECTS\talea"),
        Path::new(r"D:\Projects")
    ));
    assert!(!is_within(
        Path::new(r"\\server\share\talea"),
        Path::new(r"D:\Projects")
    ));
}

#[tokio::test]
async fn folder_outside_the_roots_is_refused_before_looking_for_it() {
    let allowed = tempfile::tempdir().unwrap();
    let access = FolderAccess::within(vec![allowed.path().to_owned()])
        .await
        .unwrap();
    let outside = allowed.path().parent().unwrap().join("does-not-exist");

    let error = access.resolve(outside).await.unwrap_err();

    assert_eq!(error.code, ErrorCode::RepositoryOutsideAllowedRoots);
}

#[tokio::test]
async fn missing_root_is_an_error() {
    let missing = tempfile::tempdir().unwrap().path().join("missing");
    let error = FolderAccess::within(vec![missing]).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::PathNotFound);
}

#[cfg(unix)]
#[tokio::test]
async fn link_that_leaves_the_roots_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let allowed = folder.path().join("allowed");
    let secret = folder.path().join("secret");
    std::fs::create_dir(&allowed).unwrap();
    std::fs::create_dir(&secret).unwrap();
    std::os::unix::fs::symlink(&secret, allowed.join("link")).unwrap();
    let access = FolderAccess::within(vec![allowed.clone()]).await.unwrap();

    let error = access.resolve(allowed.join("link")).await.unwrap_err();

    assert_eq!(error.code, ErrorCode::RepositoryOutsideAllowedRoots);
}

#[cfg(unix)]
#[tokio::test]
async fn new_folder_that_is_already_a_link_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let allowed = folder.path().join("allowed");
    std::fs::create_dir(&allowed).unwrap();
    std::os::unix::fs::symlink(folder.path(), allowed.join("link")).unwrap();
    let access = FolderAccess::within(vec![allowed.clone()]).await.unwrap();
    let error = access.resolve_new(allowed.join("link")).await.unwrap_err();
    assert_eq!(error.code, ErrorCode::RepositoryOutsideAllowedRoots);
    assert!(access.resolve_new(allowed.join("new")).await.is_ok());
}

#[tokio::test]
async fn relative_paths_are_refused() {
    let error = FolderAccess::Everywhere
        .resolve(PathBuf::from("talea"))
        .await
        .unwrap_err();
    assert_eq!(error.code, ErrorCode::PathNotFound);
}
