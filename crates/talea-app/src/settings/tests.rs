use std::path::{Path, PathBuf};

use talea_core::{Program, ProgramKind, Repository, RepositoryLayout};

use super::{Approvals, FILE, INVALID, MOST_RECENT, Settings};

fn repository(folder: &Path) -> Repository {
    Repository::new(RepositoryLayout::WorkTree {
        work_tree: folder.to_owned(),
        git_dir: folder.join(".git"),
        common_dir: folder.join(".git"),
    })
    .unwrap()
}

async fn recent_names(settings: &Settings) -> Vec<String> {
    let recent = settings.recent().await.unwrap();
    recent.into_iter().map(|recent| recent.name).collect()
}

#[tokio::test]
async fn recent_repositories_are_remembered_from_the_last_one() {
    let folder = tempfile::tempdir().unwrap();
    let settings = Settings::in_folder(folder.path().to_owned());
    assert_eq!(settings.recent().await.unwrap(), []);
    for name in ["one", "two", "one"] {
        let opened = repository(&PathBuf::from("/work").join(name));
        settings.remember(&opened).await.unwrap();
    }

    // Un altro processo, per esempio il servizio web, vede le stesse cose.
    let other = Settings::in_folder(folder.path().to_owned());
    assert_eq!(recent_names(&other).await, ["one", "two"]);
    let path = other.recent().await.unwrap()[0].path.clone();
    other.forget(path).await.unwrap();
    assert_eq!(recent_names(&settings).await, ["two"]);

    for number in 0..MOST_RECENT * 2 {
        let opened = repository(&PathBuf::from("/work").join(number.to_string()));
        settings.remember(&opened).await.unwrap();
    }
    assert_eq!(recent_names(&settings).await.len(), MOST_RECENT);
}

/// Finestra e servizio possono salvare nello stesso istante.
#[tokio::test]
async fn changes_made_together_are_all_kept() {
    let folder = tempfile::tempdir().unwrap();
    let changes = (0..10).map(|number| {
        let settings = Settings::in_folder(folder.path().to_owned());
        let opened = repository(&PathBuf::from("/work").join(number.to_string()));
        tokio::spawn(async move { settings.remember(&opened).await })
    });
    for change in changes.collect::<Vec<_>>() {
        change.await.unwrap().unwrap();
    }
    let settings = Settings::in_folder(folder.path().to_owned());
    assert_eq!(settings.recent().await.unwrap().len(), 10);
}

#[tokio::test]
async fn trust_belongs_to_a_repository_and_not_to_its_place() {
    let folder = tempfile::tempdir().unwrap();
    let settings = Settings::forgetful();
    let layout = repository(folder.path()).layout;
    let program = |command: &str, version: Option<&str>| {
        Approvals::needed_for(&[Program {
            kind: ProgramKind::Program,
            origin: "hooks/pre-commit".to_owned(),
            command: command.to_owned(),
            version: version.map(str::to_owned),
            is_from_repository: true,
        }])
    };
    let seen = program(".husky/pre-commit", Some("1"));
    let is_trusted = async |layout: &RepositoryLayout| {
        let approvals = settings.approvals(layout).await.unwrap();
        approvals.is_some_and(|approvals| approvals.cover(&seen))
    };
    std::fs::create_dir(folder.path().join(".git")).unwrap();
    assert!(!is_trusted(&layout).await);
    settings.trust(&layout, seen.clone()).await.unwrap();
    assert!(is_trusted(&layout).await);
    // Con un altro contenuto è un altro hook. Approvato anche quello, valgono tutti e due.
    let changed = program(".husky/pre-commit", Some("2"));
    let approvals = settings.approvals(&layout).await.unwrap().unwrap();
    assert!(!approvals.cover(&changed));
    settings.trust(&layout, changed.clone()).await.unwrap();
    let approvals = settings.approvals(&layout).await.unwrap().unwrap();
    assert!(approvals.cover(&changed));
    assert!(is_trusted(&layout).await);

    // Un'altra cartella con un file `.git` che porta agli stessi dati, ma con file diversi.
    let borrowed = RepositoryLayout::WorkTree {
        work_tree: folder.path().join("elsewhere"),
        git_dir: folder.path().join(".git"),
        common_dir: folder.path().join(".git"),
    };
    assert!(!is_trusted(&borrowed).await);

    // Un altro repository allo stesso posto. Il vecchio cambia nome invece di sparire: Windows
    // ridarebbe la stessa data di creazione a una cartella ricreata entro pochi secondi.
    std::fs::rename(folder.path().join(".git"), folder.path().join("old")).unwrap();
    std::fs::create_dir(folder.path().join("new")).unwrap();
    std::fs::rename(folder.path().join("new"), folder.path().join(".git")).unwrap();
    assert!(!is_trusted(&layout).await);

    settings.trust(&layout, seen.clone()).await.unwrap();
    settings.distrust(&layout).await.unwrap();
    assert!(!is_trusted(&layout).await);
}

#[tokio::test]
async fn unknown_entries_survive_and_invalid_files_are_set_aside() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join(FILE);
    let settings = Settings::in_folder(folder.path().to_owned());
    std::fs::write(&file, r#"{ "fromTheFuture": [1, 2] }"#).unwrap();
    let opened = repository(Path::new("/work/talea"));
    settings.remember(&opened).await.unwrap();
    let content = std::fs::read_to_string(&file).unwrap();
    assert!(content.contains("fromTheFuture"), "{content}");

    std::fs::write(&file, "not JSON").unwrap();
    assert_eq!(settings.recent().await.unwrap(), []);
    settings.remember(&opened).await.unwrap();
    assert_eq!(recent_names(&settings).await, ["talea"]);
    let invalid = std::fs::read_to_string(folder.path().join(INVALID)).unwrap();
    assert_eq!(invalid, "not JSON");
}

/// Fra le impostazioni di un repository può esserci un token, che chi legge questo file non deve trovare.
#[tokio::test]
async fn what_was_approved_is_not_written_in_the_file() {
    let folder = tempfile::tempdir().unwrap();
    let settings = Settings::in_folder(folder.path().to_owned());
    std::fs::create_dir(folder.path().join(".git")).unwrap();
    let layout = repository(folder.path()).layout;
    let header = Approvals::needed_for(&[Program {
        kind: ProgramKind::Setting,
        origin: "http.https://example.com/.extraheader".to_owned(),
        command: "AUTHORIZATION: basic secret-token".to_owned(),
        version: None,
        is_from_repository: true,
    }]);
    settings.trust(&layout, header.clone()).await.unwrap();
    let written = std::fs::read_to_string(folder.path().join(FILE)).unwrap();
    assert!(!written.contains("secret-token") && !written.contains("extraheader"));
    let approvals = settings.approvals(&layout).await.unwrap().unwrap();
    assert!(approvals.cover(&header));

    // Una versione precedente scriveva i comandi: il resto del file vale ancora, e ai programmi si torna a chiedere.
    let old = written.replace(
        "\"approved\":",
        "\"approvals\": { \"x\": [\"y\"] }, \"other\":",
    );
    assert_ne!(old, written);
    std::fs::write(folder.path().join(FILE), old).unwrap();
    let approvals = settings.approvals(&layout).await.unwrap().unwrap();
    assert!(!approvals.cover(&header));
}
