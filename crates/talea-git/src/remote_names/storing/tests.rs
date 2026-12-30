use std::collections::BTreeMap;

use talea_core::{CommitId, RepositoryLayout, WhyLeftOut};

use super::super::learned::Learned;
use super::{NAME, read, write};
use crate::object_id::ObjectId;

#[test]
fn what_was_learned_is_read_again() {
    let folder = tempfile::tempdir().unwrap();
    let layout = RepositoryLayout::Bare {
        git_dir: folder.path().to_owned(),
    };
    assert!(read(&layout).is_empty());
    let mut learned = Learned::default();
    for digit in ["3", "2", "1"] {
        learned.own("release/1.0", CommitId::parse(&digit.repeat(40)));
    }
    learned.own("sent", None);
    learned.saw("old", CommitId::parse(&"4".repeat(40)));
    learned.saw("older", None);
    learned.leave_place("strange", None);
    learned.fail("busy");
    let same = |other: &str| WhyLeftOut::SameFile {
        other: other.to_owned(),
    };
    let followed = "Topic".to_owned();
    let left_out = [
        ("Main".to_owned(), same("main")),
        ("aux".to_owned(), WhyLeftOut::NotAllowed),
        ("busy".to_owned(), WhyLeftOut::NotWritten),
        ("endless".to_owned(), WhyLeftOut::TooLong),
        ("topic".to_owned(), WhyLeftOut::InPlaceOf { followed }),
    ];
    for (name, why) in left_out {
        learned.leave_out(&name, why);
    }
    let tags = [
        ("V1".to_owned(), same("v1")),
        ("busy".to_owned(), WhyLeftOut::NotWritten),
        ("endless".to_owned(), WhyLeftOut::TooLong),
        ("nul".to_owned(), WhyLeftOut::NotAllowed),
    ];
    learned.leave_out_tags(tags.into());
    let absent = ObjectId::parse(&"2".repeat(40)).map(|target| ("v2".to_owned(), target));
    learned.remember_absent_tags(absent.into_iter().collect());
    let known = BTreeMap::from([("origin".to_owned(), learned)]);
    write(&layout, &known).unwrap();
    assert_eq!(read(&layout), known);
    // Un server può rispondere qualsiasi cosa.
    let mut strange = known.clone();
    let own = strange.get_mut("origin").unwrap();
    own.leave_out("x own main", WhyLeftOut::NotAllowed);
    write(&layout, &strange).unwrap();
    assert_eq!(read(&layout), known);
    // Chi ci ha messo le mani non fa danni.
    let strange = "origin\norigin seen a b c\norigin own ../x\n\n origin own x\norigin else x\n";
    std::fs::write(folder.path().join(NAME), strange).unwrap();
    let left = read(&layout);
    assert!(left.values().all(|learned| learned.owners.is_empty()));
}
