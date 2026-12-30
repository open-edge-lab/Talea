use std::collections::BTreeMap;

use talea_core::{RepositoryLayout, WhyLeftOut};

use super::super::learned::Learned;
use super::super::writable::Room;
use super::Evidence;
use crate::work_file::IS_CASE_IGNORED;

/// Un branch che un locale segue, e che Talea aveva già visto nel remoto con quel nome.
fn sure_of(names: &[&str]) -> Learned {
    let mut before = Learned::default();
    for name in names {
        before.own(name, None);
    }
    before
}

fn owners(learned: &Learned) -> Vec<&str> {
    learned
        .owners
        .values()
        .map(|owner| owner.name.as_str())
        .collect()
}

/// Chi resta fuori, con quello con cui si confonde.
fn left_out(learned: &Learned) -> BTreeMap<&str, &str> {
    let names = learned.left_out.iter().map(|(name, why)| {
        let other = match why {
            WhyLeftOut::NotAllowed | WhyLeftOut::TooLong | WhyLeftOut::NotWritten => "",
            WhyLeftOut::SameFile { other } => other,
            WhyLeftOut::InPlaceOf { followed } => followed,
        };
        (name.as_str(), other)
    });
    names.collect()
}

#[test]
fn only_the_main_branch_and_the_followed_ones_are_sure() {
    if !IS_CASE_IGNORED {
        return;
    }
    let before = sure_of(&["topic", "Main"]);
    let listed = [
        "main", "Main", "topic", "Topic", "develop", "Develop", "bugs/fix", "Bugs/fix", "alone",
    ];
    let evidence = Evidence {
        listed: listed.into(),
        unreadable: ["x\u{fffd}"].into(),
        main: Some("main"),
        followed: ["topic", "Main", "develop", "bugs/fix"].into(),
        here: ["main", "topic", "develop", "bugs/fix"].into(),
        before: Some(&before),
        ..Evidence::default()
    };
    let decision = evidence.decide();
    let owned = ["alone", "develop", "main", "topic"];
    assert_eq!(owners(&decision.learned), owned);
    // `bugs/fix` lo segue un branch, ma può aver preso il nome da come il disco scriveva la cartella.
    let expected = [
        ("Main", "main"),
        ("Topic", "topic"),
        ("Develop", "develop"),
        ("Bugs/fix", "bugs/fix"),
        ("bugs/fix", "Bugs/fix"),
        ("x\u{fffd}", ""),
    ];
    assert_eq!(left_out(&decision.learned), expected.into());
    assert!(decision.has_doubts);
    assert!(decision.learned.is_contested("BUGS/fix"));
}

/// Dopo che è stato eliminato nel remoto un branch tiene il suo nome, e non prende quello che gli dà il disco.
#[test]
fn whoever_is_gone_keeps_its_name() {
    let before = sure_of(&["release/1.0"]);
    let shown = if IS_CASE_IGNORED {
        "Release/1.0"
    } else {
        "release/1.0"
    };
    let evidence = Evidence {
        listed: ["main"].into(),
        here: [shown].into(),
        before: Some(&before),
        ..Evidence::default()
    };
    let learned = evidence.decide().learned;
    assert!(learned.is_sure_of("release/1.0"));
    assert_eq!(learned.spell(&[shown]), [Some("release/1.0".to_owned())]);
}

/// Il branch seguito non c'è più, e ne è nato uno che per il disco è lo stesso: non deve prenderne il posto. Se nessuno
/// lo seguiva, può.
#[test]
fn nobody_replaces_a_followed_branch_that_is_gone() {
    if !IS_CASE_IGNORED {
        return;
    }
    let before = sure_of(&["release/1.0", "old"]);
    let evidence = Evidence {
        listed: ["main", "Release/1.0", "Old"].into(),
        main: Some("main"),
        followed: ["release/1.0"].into(),
        here: ["release/1.0", "old"].into(),
        before: Some(&before),
        ..Evidence::default()
    };
    let decision = evidence.decide();
    assert_eq!(owners(&decision.learned), ["main", "Old", "release/1.0"]);
    let why = &decision.learned.left_out["Release/1.0"];
    let followed = "release/1.0".to_owned();
    assert_eq!(*why, WhyLeftOut::InPlaceOf { followed });
    assert!(!decision.has_doubts);
}

/// `Main/x` vorrebbe una cartella dove c'è il file `main`.
#[test]
fn a_folder_never_takes_the_place_of_a_branch_in_use() {
    if !IS_CASE_IGNORED {
        return;
    }
    let before = sure_of(&["topic"]);
    let listed = [
        "main",
        "Main/x",
        "topic",
        "Topic/a/b",
        "Feature",
        "feature/a",
        "feature/b",
    ];
    let mut evidence = Evidence {
        listed: listed.into(),
        main: Some("main"),
        followed: ["topic"].into(),
        before: Some(&before),
        ..Evidence::default()
    };
    let decision = evidence.decide();
    let owned = ["feature/a", "feature/b", "main", "topic"];
    assert_eq!(owners(&decision.learned), owned);
    let out = left_out(&decision.learned);
    assert_eq!(
        out.keys().copied().collect::<Vec<_>>(),
        ["Feature", "Main/x", "Topic/a/b"]
    );
    assert_eq!((out["Main/x"], out["Topic/a/b"]), ("main", "topic"));
    // Fra `Feature` e la sua cartella si è scelto senza saperlo.
    assert!(decision.has_doubts);
    evidence.listed = ["main", "Main/x"].into();
    // Che `main` sia quello principale lo ricorda solo questo computer.
    assert!(evidence.decide().has_doubts);
    evidence.is_main_told = true;
    assert!(!evidence.decide().has_doubts);
}

/// Il team ha dato un altro nome al branch principale, e uno sconosciuto ha creato di nuovo quello di prima.
#[test]
fn the_main_branch_known_here_may_be_an_old_one() {
    if !IS_CASE_IGNORED {
        return;
    }
    let mut evidence = Evidence {
        listed: ["Master", "master", "other"].into(),
        main: Some("Master"),
        ..Evidence::default()
    };
    assert!(evidence.decide().has_doubts);
    evidence.main = Some("master");
    evidence.is_main_told = true;
    let decision = evidence.decide();
    assert!(!decision.has_doubts);
    assert_eq!(owners(&decision.learned), ["master", "other"]);
    // Se nessuno gli somiglia non c'è nulla da chiedere.
    evidence.listed = ["Master", "other"].into();
    evidence.main = Some("Master");
    evidence.is_main_told = false;
    assert!(!evidence.decide().has_doubts);
}

/// `main.LOCK` è il file con cui git prenota `main`, e `head` quello che ricorda il branch principale.
#[test]
fn nobody_takes_the_place_of_a_file_of_git() {
    if !IS_CASE_IGNORED {
        return;
    }
    let repository = RepositoryLayout::Bare {
        git_dir: "/r.git".into(),
    };
    let evidence = Evidence {
        listed: ["main", "main.LOCK", "head", "Head/x"].into(),
        here: ["main", "topic.LOCK"].into(),
        room: Room::for_branches(&repository, "origin", false),
        ..Evidence::default()
    };
    let learned = evidence.decide().learned;
    assert_eq!(owners(&learned), ["main"]);
    assert_eq!(
        left_out(&learned).into_keys().collect::<Vec<_>>(),
        ["Head/x", "head", "main.LOCK"]
    );
}

/// Un posto che non si è potuto liberare non è di nessuno, finché nel remoto c'è chi lo vuole e anche dopo.
#[test]
fn a_place_that_was_not_freed_has_no_name() {
    let mut before = sure_of(&["release/2.0", "topic"]);
    before.leave_place("release/2.0", None);
    assert_eq!(before.spell(&["release/2.0"]), [None]);
    assert!(!before.is_confused("release/2.0"));
    let evidence = Evidence {
        listed: ["main"].into(),
        here: ["release/2.0", "topic"].into(),
        before: Some(&before),
        ..Evidence::default()
    };
    let learned = evidence.decide().learned;
    assert_eq!(owners(&learned), ["main", "topic"]);
}

/// Anche dove il disco distingue le maiuscole un branch può nascere dove ce n'era uno, che nel remoto non c'è più.
#[test]
fn whoever_is_gone_gives_way() {
    let before = sure_of(&["topic", "gone"]);
    let evidence = Evidence {
        listed: ["main", "topic/part"].into(),
        followed: ["topic"].into(),
        here: ["gone", "topic", "seen"].into(),
        before: Some(&before),
        ..Evidence::default()
    };
    let learned = evidence.decide().learned;
    assert_eq!(owners(&learned), ["gone", "main", "seen", "topic/part"]);
    assert!(learned.is_in_the_way("topic"));
    assert!(learned.is_sure_of("gone") && !learned.is_sure_of("seen"));
    assert!(learned.left_out.is_empty());
}
