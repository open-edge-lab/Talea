use talea_core::RepositoryPath;

use super::WorkFile;

#[test]
fn a_file_is_not_looked_for_behind_another_one() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    std::fs::create_dir(root.join("folder")).unwrap();
    std::fs::write(root.join("folder/file"), "").unwrap();
    let find = |path: &str| WorkFile::find(root, &RepositoryPath::parse(path).unwrap());
    let is_executable = false;
    assert_eq!(find("folder/file"), WorkFile::File { is_executable });
    assert_eq!(find("folder"), WorkFile::Folder);
    assert_eq!(find("folder/other"), WorkFile::Missing);
    assert_eq!(find("missing/other"), WorkFile::Missing);
    assert_eq!(find("folder/file/inside"), WorkFile::Obstructed);
}

/// Per i programmi più vecchi: chi lo seguisse scriverebbe in un altro file.
#[cfg(windows)]
#[test]
fn a_short_name_does_not_lead_to_another_file() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    for name in ["..git", ".git", "a long folder"] {
        std::fs::create_dir(root.join(name)).unwrap();
    }
    std::fs::write(root.join("OWN~1"), "").unwrap();
    let find = |path: &str| WorkFile::find(root, &RepositoryPath::parse(path).unwrap());
    // Un file può chiamarsi davvero così.
    let is_executable = false;
    assert_eq!(find("OWN~1"), WorkFile::File { is_executable });
    assert_eq!(find("own~1"), WorkFile::File { is_executable });
    assert_eq!(find("OWN~2"), WorkFile::Missing);
    for (name, short) in [("..git", "GIT~1"), ("a long folder", "ALONGF~1")] {
        // Alcuni dischi non danno un secondo nome.
        if root.join(short).exists() {
            let inside = find(&format!("{short}/file"));
            assert_eq!(inside, WorkFile::Obstructed, "{name}");
            assert_eq!(find(short), WorkFile::Obstructed, "{name}");
        }
    }
}

/// Chi la aprisse aspetterebbe che qualcun altro ci scriva.
#[cfg(unix)]
#[test]
fn a_pipe_is_not_a_file() {
    let folder = tempfile::tempdir().unwrap();
    let pipe = folder.path().join("pipe");
    let made = std::process::Command::new("mkfifo").arg(&pipe).status();
    assert!(made.unwrap().success());
    let path = RepositoryPath::parse("pipe").unwrap();
    assert_eq!(WorkFile::find(folder.path(), &path), WorkFile::Folder);
}
