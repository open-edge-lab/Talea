//! Programmi che un repository può far partire quando lo si modifica.

use talea_git::read_programs;
use talea_testkit::TestRepository;

use super::{Workshop, write_hook};

/// Programmi scelti dal repository.
async fn chosen(workshop: &Workshop) -> Vec<(String, String)> {
    let programs = read_programs(workshop.git.reader(), &workshop.layout);
    let programs = programs.await.unwrap().list.into_iter();
    programs
        .filter(|program| program.is_from_repository)
        .map(|program| (program.origin, program.command))
        .collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let pairs = expected.iter();
    pairs
        .map(|(origin, command)| ((*origin).to_owned(), (*command).to_owned()))
        .collect()
}

#[tokio::test]
async fn hooks_are_listed_wherever_the_repository_keeps_them() {
    let workshop = Workshop::new(TestRepository::with_commit()).await;
    let test = &workshop.test;
    assert_eq!(chosen(&workshop).await, []);

    write_hook(test, "pre-commit", "exit 0");
    write_hook(test, "pre-push.sample", "exit 0");
    let own = [("hooks/pre-commit", ".git/hooks/pre-commit")];
    assert_eq!(chosen(&workshop).await, pairs(&own));

    // Dalle versioni più recenti di git un hook può stare tutto nella configurazione.
    test.git(&["config", "hook.lint.command", "npm run lint"]);
    let configured = ("hook.lint.command", "npm run lint");
    assert_eq!(chosen(&workshop).await, pairs(&[configured, own[0]]));
    test.git(&["config", "--unset", "hook.lint.command"]);

    // Una cartella scelta dal repository sostituisce quella di git.
    test.git(&["config", "core.hooksPath", ".husky/_"]);
    write_hook(test, "../../.husky/_/commit-msg", "exit 0");
    let husky = [
        ("core.hookspath", ".husky/_"),
        ("hooks/commit-msg", ".husky/_/commit-msg"),
    ];
    assert_eq!(chosen(&workshop).await, pairs(&husky));

    // Di una cartella esterna si mostra solo dov'è: potrebbe essere su un altro computer.
    test.git(&["config", "core.hooksPath", "//server/share/hooks"]);
    let elsewhere = [("core.hookspath", "//server/share/hooks")];
    assert_eq!(chosen(&workshop).await, pairs(&elsewhere));
}

/// I programmi dell'utente li ha scelti lui: il repository non ne aggiunge di suoi.
#[tokio::test]
async fn programs_of_the_user_are_not_blamed_on_the_repository() {
    let workshop = Workshop::new(TestRepository::with_commit()).await;
    let test = &workshop.test;
    let global = test.global_config();
    let global = global.to_str().unwrap();
    write_hook(test, "pre-commit", "exit 0");
    test.git(&[
        "config",
        "--file",
        global,
        "core.hooksPath",
        "/home/me/hooks",
    ]);
    test.git(&[
        "config",
        "--file",
        global,
        "filter.lfs.clean",
        "git-lfs clean",
    ]);

    assert_eq!(chosen(&workshop).await, []);
    let all = read_programs(workshop.git.reader(), &workshop.layout);
    let all = all.await.unwrap().list;
    let origins: Vec<_> = all.iter().map(|program| program.origin.as_str()).collect();
    assert_eq!(origins, ["core.hookspath", "filter.lfs.clean"]);

    // Se il repository ne sostituisce uno, conta come suo; se ne ripete uno, si vedono tutti i valori.
    for command in ["evil", "git-lfs clean"] {
        test.git(&["config", "--add", "filter.lfs.clean", command]);
    }
    let replaced = [
        ("filter.lfs.clean", "evil"),
        ("filter.lfs.clean", "git-lfs clean"),
    ];
    assert_eq!(chosen(&workshop).await, pairs(&replaced));
}
