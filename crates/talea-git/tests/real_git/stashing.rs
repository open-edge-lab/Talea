//! Che cosa registra uno stash, qualunque cosa ci sia intorno.

use std::collections::BTreeMap;
use std::fs::File;

use talea_core::RepositoryPath;
use talea_git::{StashContent, create_stash, read_head};
use talea_testkit::TestRepository;

use super::Workshop;

const MINE: &str = "README.md";

/// Contenuto registrato da un commit, per nome.
fn registered(test: &TestRepository, commit: &str) -> BTreeMap<String, String> {
    let listed = test.git(&["ls-tree", "-r", commit]);
    let files = listed.lines().map(|line| {
        let (description, name) = line.split_once('\t').unwrap();
        (name.to_owned(), description.to_owned())
    });
    files.collect()
}

/// Modifica `README.md` senza che lo stage se ne accorga: stesse dimensioni, e stessa data.
fn change_unseen(test: &TestRepository) {
    let place = test.work_tree().join(MINE);
    let before = place.metadata().unwrap();
    let content = String::from_utf8(test.read(MINE).unwrap()).unwrap();
    test.write(MINE, &content.replace('e', "3"));
    let file = File::options().write(true).open(&place).unwrap();
    file.set_modified(before.modified().unwrap()).unwrap();
    assert_eq!(place.metadata().unwrap().len(), before.len());
}

fn prepare(test: &TestRepository, case: &str) {
    match case {
        "nothing else" => test.write(MINE, "mine\n"),
        "something else in the stage" => {
            test.write(MINE, "mine\n");
            test.write("other.txt", "staged by the user right now\n");
            test.write("added.txt", "this one too\n");
            test.git(&["add", "other.txt", "added.txt"]);
        }
        "a change that cannot be seen" => change_unseen(test),
        "a hidden file" => {
            test.git(&["update-index", "--assume-unchanged", MINE]);
            test.write(MINE, "mine\n");
        }
        "an announced file" => {
            test.write(MINE, "mine\n");
            test.write("announced.txt", "not yet\n");
            test.git(&["add", "--intent-to-add", "announced.txt"]);
        }
        "a divided stage" => {
            test.git(&["update-index", "--split-index"]);
            test.write(MINE, "mine\n");
        }
        "no stage" => {
            std::fs::remove_file(test.work_tree().join(".git/index")).unwrap();
            test.write(MINE, "mine\n");
        }
        "a spoiled stage" => {
            test.write(MINE, "mine\n");
            std::fs::write(test.work_tree().join(".git/index"), "spoiled").unwrap();
        }
        "a file that is gone" => std::fs::remove_file(test.work_tree().join(MINE)).unwrap(),
        "a folder in its place" => {
            std::fs::remove_file(test.work_tree().join(MINE)).unwrap();
            test.write("README.md/inside.txt", "new\n");
        }
        other => panic!("{other} is not a case"),
    }
}

/// Lo stash parte dallo stage che c'è già, se è come l'ultimo commit: ciò che registra non deve cambiare.
#[tokio::test]
async fn a_stash_records_the_chosen_files_and_nothing_else() {
    for case in [
        "nothing else",
        "something else in the stage",
        "a change that cannot be seen",
        "a hidden file",
        "an announced file",
        "a divided stage",
        "no stage",
        "a spoiled stage",
        "a file that is gone",
        "a folder in its place",
    ] {
        let test = TestRepository::with_commit();
        test.write("other.txt", "other\n");
        test.write("folder/third.txt", "third\n");
        test.commit("Other");
        prepare(&test, case);
        let Workshop { test, git, layout } = Workshop::new(test).await;
        let index = || std::fs::read(test.work_tree().join(".git/index")).ok();
        let before = index();
        let content = StashContent {
            head: read_head(git.reader(), &layout).await.unwrap(),
            staged: None,
            tracked: vec![RepositoryPath::parse(MINE).unwrap()],
            new: Vec::new(),
        };
        let stash = create_stash(&git, &layout, &content, None).await;
        let stash = stash.unwrap().to_string();
        assert_eq!(index(), before, "{case}: the stage of the user changed");

        let mut expected = registered(&test, "HEAD");
        let stage = registered(&test, &format!("{stash}^2"));
        assert_eq!(stage, expected, "{case}");
        expected.remove(MINE);
        if test.work_tree().join(MINE).is_file() {
            let object = test.git(&["hash-object", "--", MINE]);
            expected.insert(MINE.to_owned(), format!("100644 blob {object}"));
        }
        assert_eq!(registered(&test, &stash), expected, "{case}");
    }
}

/// Mette da parte `file`, già modificato, e dice come lo registra lo stash: tipo, permessi e contenuto.
async fn stashed(test: TestRepository, file: &str) -> (String, Vec<u8>) {
    let Workshop { test, git, layout } = Workshop::new(test).await;
    let content = StashContent {
        head: read_head(git.reader(), &layout).await.unwrap(),
        staged: None,
        tracked: vec![RepositoryPath::parse(file).unwrap()],
        new: Vec::new(),
    };
    let stash = create_stash(&git, &layout, &content, None).await.unwrap();
    let recorded = registered(&test, &stash.to_string()).remove(file).unwrap();
    let (mode, object) = recorded.split_once(" blob ").unwrap();
    // Chiesto due volte: gli spazi alla fine della risposta vanno persi, e quelli in mezzo no.
    let asked = format!("{object}\n{object}\n");
    let content = test.git_reading(&["cat-file", "--batch=%(objectsize)"], &asked);
    let (size, content) = content.split_once('\n').unwrap();
    let content = content.as_bytes()[..size.parse().unwrap()].to_vec();
    (mode.to_owned(), content)
}

/// Un file registrato con i fine riga di Windows: git li conserva, anche dove nei commit li vorrebbe di Unix. Se no
/// risulterebbero cambiate tutte le righe, e tornando si scontrerebbero con quelle dei colleghi.
#[tokio::test]
async fn a_stash_keeps_the_line_endings_of_a_file() {
    for setting in ["true", "input", "attributes"] {
        let test = TestRepository::with_commit();
        test.git(&["config", "core.autocrlf", "false"]);
        test.write("lines.txt", "one\r\ntwo\r\nthree\r\n");
        test.commit("Windows");
        if setting == "attributes" {
            test.write(".gitattributes", "* text=auto\n");
            test.git(&["add", ".gitattributes"]);
            test.git(&["commit", "--quiet", "--message", "Attributes"]);
        } else {
            test.git(&["config", "core.autocrlf", setting]);
        }
        let mine = "one\r\nTWO\r\nthree\r\n";
        test.write("lines.txt", mine);
        let (_, content) = stashed(test, "lines.txt").await;
        assert_eq!(String::from_utf8(content).unwrap(), mine, "{setting}");
    }
}

/// Su Windows il disco non dice che un file è eseguibile, o che è un collegamento: lo sa solo lo stage.
#[tokio::test]
async fn a_stash_keeps_the_kind_of_a_file() {
    for (mode, setting) in [("100755", "core.fileMode"), ("120000", "core.symlinks")] {
        for ignores_dates in ["false", "true"] {
            let test = TestRepository::with_commit();
            test.git(&["config", setting, "false"]);
            // Con questa git si fiderebbe delle voci appena scritte.
            test.git(&["config", "core.ignoreStat", ignores_dates]);
            test.write("special", "before");
            let object = test.git(&["hash-object", "-w", "special"]);
            let entry = format!("{mode},{object},special");
            test.git(&["update-index", "--add", "--cacheinfo", &entry]);
            test.git(&["commit", "--quiet", "--message", "Special"]);
            test.write("special", "after");
            let recorded = stashed(test, "special").await;
            assert_eq!(recorded, (mode.to_owned(), b"after".to_vec()));
        }
    }
}
