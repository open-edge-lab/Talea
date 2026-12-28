//! Che cosa può esserci nella cartella quando arrivano i commit di un collega, e che cosa può arrivare. Le parole
//! scritte da ognuno sono uniche: se una sparisce, si sa di chi era.

use talea_testkit::TestRepository;

/// Un tipo di modifica, con il suo nome.
pub type Change = (&'static str, fn(&TestRepository));

/// Compare in ogni riga scritta dal collega.
pub const THEIR_WORD: &str = "THEIRS";

/// Finiscono così le parole nelle righe che nessun altro cambia: restano, qualunque versione si scelga per le altre.
pub const APART: &str = "-APART";

/// Venti righe, di cui alcune cambiate.
fn lines(changed: &[(usize, &str)]) -> String {
    let line = |number: usize| {
        let changed = changed.iter().find(|(known, _)| *known == number);
        changed.map_or_else(
            || format!("line {number}\n"),
            |(_, text)| format!("{text}\n"),
        )
    };
    (1..=20).map(line).collect()
}

fn remove(test: &TestRepository, name: &str) {
    std::fs::remove_file(test.work_tree().join(name)).unwrap();
}

/// Il primo commit, uguale per tutti e due.
pub fn write_base(test: &TestRepository) {
    for name in ["shared.txt", "other.txt"] {
        test.write(name, &lines(&[]));
    }
    test.write("crlf.txt", &lines(&[]).replace('\n', "\r\n"));
    test.write("data.bin", "\0\u{1}\0");
    test.write(".gitignore", "*.env\n");
}

/// Tutto ciò che si può avere in sospeso: una versione in stage e un'altra nella cartella, un file cambiato, uno nuovo.
pub const MY_WORK: Change = ("a bit of everything", |test| {
    test.write("shared.txt", &lines(&[(3, "MINE-STAGED")]));
    test.git(&["add", "shared.txt"]);
    test.write("shared.txt", &lines(&[(3, "MINE-SHARED")]));
    test.write("other.txt", &lines(&[(3, "MINE-OTHER")]));
    test.write("new.txt", "MINE-NEW\n");
});

/// Il lavoro che non è ancora in un commit.
pub const MINE: &[Change] = &[
    ("nothing", |_| {}),
    ("changed", |test| {
        test.write("shared.txt", &lines(&[(3, "MINE-WORK")]));
    }),
    ("staged", |test| {
        test.write("shared.txt", &lines(&[(3, "MINE-STAGED")]));
        test.git(&["add", "shared.txt"]);
    }),
    ("staged then changed", |test| {
        test.write("shared.txt", &lines(&[(3, "MINE-STAGED")]));
        test.git(&["add", "shared.txt"]);
        test.write("shared.txt", &lines(&[(3, "MINE-WORK")]));
    }),
    ("changed in two places", |test| {
        let lines = lines(&[(3, "MINE-WORK"), (18, "MINE-APART")]);
        test.write("shared.txt", &lines);
        test.write("other.txt", &lines.replace("MINE-WORK", "line 3"));
    }),
    ("new", |test| test.write("new.txt", "MINE-WORK\n")),
    ("new staged", |test| {
        test.write("new.txt", "MINE-STAGED\n");
        test.git(&["add", "new.txt"]);
    }),
    ("new staged then changed", |test| {
        test.write("new.txt", "MINE-STAGED\n");
        test.git(&["add", "new.txt"]);
        test.write("new.txt", "MINE-WORK\n");
    }),
    ("announced", |test| {
        test.write("new.txt", "MINE-WORK\n");
        test.git(&["add", "--intent-to-add", "new.txt"]);
    }),
    ("new in a folder", |test| {
        test.write("folder/deep/new.txt", "MINE-WORK\n");
    }),
    ("deleted", |test| remove(test, "shared.txt")),
    ("deleted staged", |test| {
        test.git(&["rm", "--quiet", "shared.txt"]);
    }),
    ("renamed and changed", |test| {
        test.git(&["mv", "shared.txt", "moved.txt"]);
        test.write("moved.txt", &lines(&[(3, "MINE-WORK")]));
    }),
    ("emptied", |test| test.write("shared.txt", "")),
    ("folder in its place", |test| {
        remove(test, "shared.txt");
        test.write("shared.txt/inner.txt", "MINE-WORK\n");
    }),
    ("no final newline", |test| {
        test.write("shared.txt", &format!("{}MINE-WORK", lines(&[])));
    }),
    ("windows endings", |test| {
        let text = lines(&[(3, "MINE-WORK")]).replace('\n', "\r\n");
        test.write("crlf.txt", &text);
    }),
    ("binary", |test| {
        test.write("data.bin", "\0\u{1}MINE-WORK\0");
    }),
    ("ignored", |test| test.write("local.env", "MINE-WORK\n")),
    ("skip-worktree", |test| {
        test.write("other.txt", &lines(&[(3, "MINE-WORK")]));
        test.git(&["update-index", "--skip-worktree", "other.txt"]);
    }),
    ("assume-unchanged", |test| {
        test.write("other.txt", &lines(&[(3, "MINE-WORK")]));
        test.git(&["update-index", "--assume-unchanged", "other.txt"]);
    }),
];

/// Il collega cambia gli stessi file, ma in altri punti.
pub const OTHER_LINES: Change = ("other lines", |test| {
    test.write("shared.txt", &lines(&[(15, "THEIRS")]));
    test.write("other.txt", &lines(&[(15, "THEIRS")]));
    let text = lines(&[(15, "THEIRS")]).replace('\n', "\r\n");
    test.write("crlf.txt", &text);
});

/// Il collega cambia proprio le mie righe.
pub const SAME_LINES: Change = ("same lines", |test| {
    test.write("shared.txt", &lines(&[(3, "THEIRS")]));
    test.write("other.txt", &lines(&[(3, "THEIRS")]));
    let text = lines(&[(3, "THEIRS")]).replace('\n', "\r\n");
    test.write("crlf.txt", &text);
    test.write("data.bin", "\0\u{2}THEIRS\0");
});

/// Il commit del collega.
pub const THEIRS: &[Change] = &[
    ("elsewhere", |test| test.write("elsewhere.txt", "THEIRS\n")),
    OTHER_LINES,
    SAME_LINES,
    ("same lines and another", |test| {
        let lines = lines(&[(3, "THEIRS"), (10, "THEIRS-APART")]);
        test.write("shared.txt", &lines);
        test.write("other.txt", &lines);
    }),
    ("deletes", |test| {
        for name in ["shared.txt", "other.txt", "crlf.txt", "data.bin"] {
            remove(test, name);
        }
    }),
    ("renames", |test| {
        test.git(&["mv", "shared.txt", "renamed.txt"]);
    }),
    ("renames and changes", |test| {
        test.git(&["mv", "shared.txt", "renamed.txt"]);
        test.write("renamed.txt", &lines(&[(15, "THEIRS")]));
    }),
    ("adds my name", |test| {
        for name in ["new.txt", "moved.txt", "local.env", "folder/deep/new.txt"] {
            test.write(name, "THEIRS\n");
        }
    }),
    ("adds a folder", |test| {
        test.write("new.txt/inner.txt", "THEIRS\n");
        test.write("local.env/inner.txt", "THEIRS\n");
        test.write("folder", "THEIRS\n");
    }),
    ("ignores my name", |test| {
        test.write(
            ".gitignore",
            "*.env\nnew.txt\nmoved.txt\nfolder\n# THEIRS\n",
        );
    }),
    ("changes endings", |test| {
        test.write(".gitattributes", "*.txt text eol=crlf\n# THEIRS\n");
    }),
    ("folder in its place", |test| {
        remove(test, "shared.txt");
        test.write("shared.txt/theirs.txt", "THEIRS\n");
    }),
    ("only the case", |test| {
        test.git(&["mv", "shared.txt", "Shared.txt"]);
    }),
];
