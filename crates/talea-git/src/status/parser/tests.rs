use proptest::prelude::*;
use talea_core::{ChangeKind, ConflictKind, Head, Upstream};

use super::{StatusParseError, parse};

const COMMIT: &str = "1f7a3c5e9b2d4f6a8c0e1b3d5f7a9c2e4b6d8f01";
const HASHES: &str = "100644 100644 100644 aaaaaaaa bbbbbbbb";

/// Compone un output con le intestazioni di un branch e le righe indicate.
fn output(records: &[&str]) -> Vec<u8> {
    let head = [
        format!("# branch.oid {COMMIT}"),
        "# branch.head main".to_owned(),
    ];
    let records = records.iter().map(|record| (*record).to_owned());
    head.into_iter()
        .chain(records)
        .flat_map(|record| record.into_bytes().into_iter().chain([0]))
        .collect()
}

#[test]
fn branch_with_upstream_and_stash_is_read_from_headers() {
    let status = parse(&output(&[
        "# branch.upstream origin/main",
        "# branch.ab +2 -3",
        "# stash 4",
    ]))
    .unwrap();

    assert!(
        matches!(&status.head, Head::Branch { name, commit } if name == "main" && commit.to_string() == COMMIT)
    );
    assert_eq!(
        status.upstream,
        Some(Upstream::Tracked {
            name: "origin/main".into(),
            ahead: 2,
            behind: 3
        })
    );
    assert_eq!(status.stash_count, 4);
}

#[test]
fn upstream_without_divergence_is_gone() {
    let status = parse(&output(&["# branch.upstream origin/old"])).unwrap();
    assert_eq!(
        status.upstream,
        Some(Upstream::Gone {
            name: "origin/old".into()
        })
    );
}

#[test]
fn detached_and_unborn_heads_are_distinguished() {
    let detached = format!("# branch.oid {COMMIT}\0# branch.head (detached)\0");
    assert!(matches!(
        parse(detached.as_bytes()).unwrap().head,
        Head::Detached { .. }
    ));

    let unborn = b"# branch.oid (initial)\0# branch.head main\0";
    assert_eq!(
        parse(unborn).unwrap().head,
        Head::Unborn {
            name: "main".into()
        }
    );
}

#[test]
fn file_changed_on_both_sides_appears_in_both_lists() {
    let status = parse(&output(&[&format!("1 AM N... {HASHES} src/new file.rs")])).unwrap();

    assert_eq!(status.staged[0].path, "src/new file.rs");
    assert_eq!(status.staged[0].change, ChangeKind::Added);
    assert_eq!(status.unstaged[0].path, "src/new file.rs");
    assert_eq!(status.unstaged[0].change, ChangeKind::Modified);
}

#[test]
fn rename_keeps_the_original_path() {
    let record = format!("2 R. N... {HASHES} R100 new name.txt");
    let status = parse(&output(&[&record, "old name.txt", "? later.txt"])).unwrap();

    assert_eq!(status.staged[0].path, "new name.txt");
    assert_eq!(
        status.staged[0].change,
        ChangeKind::Renamed {
            from: "old name.txt".into()
        }
    );
    assert_eq!(status.unstaged, Vec::new());
    assert_eq!(status.untracked, ["later.txt"]);
}

#[test]
fn every_conflict_is_recognized() {
    for (codes, expected) in [
        ("UU", ConflictKind::BothModified),
        ("AA", ConflictKind::BothAdded),
        ("DD", ConflictKind::BothDeleted),
        ("AU", ConflictKind::AddedByUs),
        ("UA", ConflictKind::AddedByThem),
        ("DU", ConflictKind::DeletedByUs),
        ("UD", ConflictKind::DeletedByThem),
    ] {
        let record = format!("u {codes} N... 100644 100644 100644 100644 aaaa bbbb cccc my file");
        let status = parse(&output(&[&record])).unwrap();
        assert_eq!(status.conflicted[0].path, "my file");
        assert_eq!(status.conflicted[0].conflict, expected, "{codes}");
    }
}

#[test]
fn unknown_headers_are_ignored_but_unknown_records_are_not() {
    assert!(parse(&output(&["# future.header value"])).is_ok());
    for record in [
        "x something",
        "1 M. too short",
        "1 ZZ N... 1 2 3 4 5 file",
        "2 R. N... 1 2 3 4 5 R100 x",
    ] {
        assert!(
            matches!(
                parse(&output(&[record])),
                Err(StatusParseError::InvalidRecord(_))
            ),
            "{record}"
        );
    }
}

#[test]
fn output_without_headers_is_rejected() {
    assert_eq!(
        parse(b""),
        Err(StatusParseError::MissingHeader("branch.oid"))
    );
}

proptest! {
    /// L'output di git è un dato esterno: qualunque cosa contenga, si ottiene un errore e mai un
    /// arresto.
    #[test]
    fn arbitrary_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..400)) {
        let _ = parse(&bytes);
    }

    #[test]
    fn paths_with_any_printable_character_survive(path in "[^\0]{1,60}") {
        let status = parse(&output(&[&format!("1 .M N... {HASHES} {path}")])).unwrap();
        prop_assert_eq!(&status.unstaged[0].path, &path);
    }
}
