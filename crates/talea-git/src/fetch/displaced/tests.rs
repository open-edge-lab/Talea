use super::super::listed::Listed;
use super::super::rules::FetchRules;
use super::Knowledge;
use super::Remains::{self, History, Nothing, Trace};
use crate::object_id::ObjectId;
use crate::remote_names::{Evidence, Learned, Room};
use crate::work_file::IS_CASE_IGNORED;

fn id(digit: char) -> ObjectId {
    ObjectId::parse(&digit.to_string().repeat(40)).unwrap()
}

fn sure_of(names: &[&str]) -> Learned {
    let mut learned = Learned::default();
    for name in names {
        learned.own(name, None);
    }
    learned
}

/// `there` è ciò che c'è nel remoto, `here` i nomi che si vedono qui.
fn with_knowledge<T>(
    there: &[(&str, char)],
    here: &[&str],
    before: &Learned,
    rules: &FetchRules,
    decide: impl FnOnce(&Knowledge<'_>) -> T,
) -> T {
    let lines = there
        .iter()
        .map(|(name, digit)| format!("{}\trefs/heads/{name}\n", id(*digit)));
    let listed = Listed::parse(lines.collect::<String>().as_bytes());
    let evidence = Evidence {
        listed: listed.names().collect(),
        here: here.iter().copied().collect(),
        before: Some(before),
        ..Evidence::default()
    };
    let learned = evidence.decide().learned;
    decide(&Knowledge {
        listed: &listed,
        learned: &learned,
        before: Some(before),
        rules,
        room: Room::default(),
        is_own: &|name| name.ends_with("sent"),
        was_here: &|name, _| !name.ends_with("later"),
    })
}

/// Chi se ne va, e che cosa ne resta.
fn displaced(
    there: &[(&str, char)],
    here: &[(&'static str, char)],
    before: &Learned,
    rules: &FetchRules,
) -> Vec<(&'static str, Remains)> {
    let names: Vec<_> = here.iter().map(|(name, _)| *name).collect();
    with_knowledge(there, &names, before, rules, |knowledge| {
        let shown = here.iter().map(|(name, digit)| (*name, id(*digit)));
        let found = knowledge.find_displaced(shown);
        found.iter().map(|it| (it.name, it.remains)).collect()
    })
}

#[test]
fn whoever_is_in_the_way_leaves_a_trace() {
    let usual = FetchRules::usual("origin");
    let before = sure_of(&["topic", "gone", "main"]);
    let there = [("main", '1'), ("topic/part", '2')];
    let here = [("gone", '3'), ("main", '9'), ("topic", '4')];
    let found = displaced(&there, &here, &before, &usual);
    assert_eq!(found, [("topic", Trace)]);
    // Chi non vuole più vedere quelli che non ci sono non ne vuole nemmeno la traccia.
    let mut pruning = FetchRules::usual("origin");
    pruning.prunes = true;
    let found = displaced(&there, &here, &before, &pruning);
    assert_eq!(found, [("gone", Nothing), ("topic", Trace)]);
}

#[test]
fn a_new_branch_is_not_the_old_one() {
    if !IS_CASE_IGNORED {
        return;
    }
    let usual = FetchRules::usual("origin");
    // `topic` non c'è più, ed è nato `Topic`: se si trova altrove, dove si trovava quello di prima va ricordato.
    let before = sure_of(&["topic"]);
    let found = |digit| displaced(&[("Topic", digit)], &[("topic", '1')], &before, &usual);
    assert_eq!(found('2'), [("topic", Trace)]);
    assert_eq!(found('1'), []);
    // Lo stesso branch, in una cartella scritta da altri: si riscrive, se si è mosso.
    let before = sure_of(&["release/1"]);
    let found = |digit| {
        let there = [("release/1", digit)];
        displaced(&there, &[("Release/1", '1')], &before, &usual)
    };
    assert_eq!(found('2'), [("Release/1", History)]);
    assert_eq!(found('1'), []);
    // Uno in un file e uno in un elenco.
    let here = [("Release/1", '3'), ("release/1", '1')];
    let found = displaced(&[("release/1", '1')], &here, &before, &usual);
    assert_eq!(found, [("Release/1", History), ("release/1", History)]);
}

/// Un branch eliminato resta dov'era, se è ancora dove lo ha visto Talea o se da allora lo ha inviato l'utente.
#[test]
fn whatever_somebody_wrote_later_is_not_the_same_branch() {
    let usual = FetchRules::usual("origin");
    let mut before = Learned::default();
    for name in ["topic", "sent"] {
        before.own(name, Some(id('1').as_commit()));
    }
    let found = |digit| {
        let here = [("sent", digit), ("topic", digit)];
        displaced(&[("main", '9')], &here, &before, &usual)
    };
    assert_eq!(found('1'), []);
    assert_eq!(found('2'), [("topic", Trace)]);
    // Chi riceve solo `main` ne può aggiornare un altro a mano, dal terminale.
    let mut narrow = FetchRules::usual("origin");
    narrow.receive_only("main");
    let here = [("topic", '2')];
    assert_eq!(displaced(&[("main", '9')], &here, &before, &narrow), []);
    narrow.prunes = true;
    assert_eq!(displaced(&[("main", '9')], &here, &before, &narrow), []);
    // Quello che prima qui c'era, e nel remoto no, non è quello che ci è nato adesso.
    let mut before = Learned::default();
    before.saw("topic");
    let found = |digit| displaced(&[("topic", '2')], &[("topic", digit)], &before, &usual);
    assert_eq!(found('1'), [("topic", Trace)]);
    assert_eq!(found('2'), []);
    // Mai visto: può averlo portato git dal terminale, ed è quello.
    let nothing = Learned::default();
    let found = displaced(&[("topic", '2')], &[("topic", '1')], &nothing, &usual);
    assert_eq!(found, []);
    // Uno arrivato dopo l'elenco: se nel remoto c'è, lo si saprà la prossima volta.
    before.own("later", Some(id('1').as_commit()));
    let found = displaced(&[("main", '9')], &[("later", '2')], &before, &usual);
    assert_eq!(found, []);
    // Quello che l'altra volta non si era potuto togliere non si sa che cosa sia.
    let mut before = Learned::default();
    before.own("topic", None);
    before.leave_place("topic", None);
    let found = |there| displaced(there, &[("topic", '1')], &before, &usual);
    assert_eq!(found(&[("topic", '2')]), [("topic", Trace)]);
    assert_eq!(found(&[("main", '9')]), [("topic", Trace)]);
}

/// Il disco scrive una cartella come la prima volta: di uno mai visto nel remoto non si sa il nome.
#[test]
fn a_name_never_seen_may_be_misspelled() {
    let usual = FetchRules::usual("origin");
    let there = [("main", '9')];
    let here = [
        ("a/later", '1'),
        ("a/new", '1'),
        ("a/sent", '1'),
        ("new", '1'),
    ];
    let mut before = Learned::default();
    // Talea non ha ancora visto nessuno: sono tutti di prima.
    assert_eq!(displaced(&there, &here, &before, &usual), []);
    before.note_list();
    assert_eq!(
        displaced(&there, &here, &before, &usual),
        [("a/new", Trace)]
    );
    before.saw("a/new");
    assert_eq!(displaced(&there, &here, &before, &usual), []);
}

/// Due branch che qui si confondono, e un altro programma che continua a scaricarli.
#[test]
fn whoever_passes_by_leaves_nothing() {
    if !IS_CASE_IGNORED {
        return;
    }
    let usual = FetchRules::usual("origin");
    let there = [("Fix", '1'), ("fix", '2'), ("main.LOCK", '3')];
    let nothing = Learned::default();
    let found = |fix, lock| {
        displaced(
            &there,
            &[("Fix", fix), ("main.LOCK", lock)],
            &nothing,
            &usual,
        )
    };
    assert_eq!(found('1', '3'), [("Fix", Nothing), ("main.LOCK", Nothing)]);
    assert_eq!(found('2', '3'), [("Fix", Nothing), ("main.LOCK", Nothing)]);
    // Nel remoto non c'è più.
    assert_eq!(found('4', '4'), [("Fix", Trace), ("main.LOCK", Trace)]);
    // Qui era di qualcuno.
    let before = sure_of(&["fix"]);
    let found = displaced(&there, &[("Fix", '2')], &before, &usual);
    assert_eq!(found, [("Fix", Trace)]);
}

/// Un altro programma ha scritto altro dove Talea aveva visto un branch.
#[test]
fn whatever_was_overwritten_is_remembered() {
    if !IS_CASE_IGNORED {
        return;
    }
    let usual = FetchRules::usual("origin");
    let mut before = Learned::default();
    before.own("topic", Some(id('1').as_commit()));
    let found = |there: &[(&str, char)], digit| {
        let shown = [("topic", id(digit))];
        with_knowledge(there, &["topic"], &before, &usual, |knowledge| {
            let displaced = knowledge.find_displaced(shown.into_iter());
            let found = knowledge.find_overwritten(shown.into_iter(), &displaced);
            found
                .iter()
                .map(|(name, object)| ((*name).to_owned(), *object))
                .collect::<Vec<_>>()
        })
    };
    let lost = [("topic".to_owned(), id('1'))];
    // `Topic` non c'è già più, oppure c'è ancora: proprio lì, o altrove.
    assert_eq!(found(&[("main", '9')], '2'), lost);
    assert_eq!(found(&[("Topic", '2')], '2'), lost);
    assert_eq!(found(&[("Topic", '3')], '2'), lost);
    // È ancora lui, ed è andato avanti.
    assert_eq!(found(&[("topic", '2')], '2'), []);
    assert_eq!(found(&[("topic", '3')], '2'), []);
    // È ancora lì.
    assert_eq!(found(&[("Topic", '2')], '1'), []);
}
