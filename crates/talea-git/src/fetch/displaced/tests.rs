use super::super::listed::Listed;
use super::super::rules::FetchRules;
use super::Knowledge;
use super::Remains::{self, Commits, History, Nothing};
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
    let mut output = Vec::new();
    for (name, digit) in there {
        output.extend(format!("{}\trefs/heads/", id(*digit)).bytes());
        // Uno che non è testo si scrive con il segno che lo sostituisce.
        match name.split_once('\u{fffd}') {
            Some((start, end)) => {
                output.extend([start.as_bytes(), &[0x90], end.as_bytes()].concat());
            }
            None => output.extend(name.bytes()),
        }
        output.push(b'\n');
    }
    let listed = Listed::parse(&output);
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
fn whoever_is_in_the_way_leaves_its_commits() {
    let usual = FetchRules::usual("origin");
    let before = sure_of(&["topic", "gone", "main"]);
    let there = [("main", '1'), ("topic/part", '2')];
    let here = [("gone", '3'), ("main", '9'), ("topic", '4')];
    let found = displaced(&there, &here, &before, &usual);
    assert_eq!(found, [("topic", Commits)]);
    let mut pruning = FetchRules::usual("origin");
    pruning.prunes = true;
    let found = displaced(&there, &here, &before, &pruning);
    assert_eq!(found, [("gone", Nothing), ("topic", Commits)]);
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
    assert_eq!(found('2'), [("topic", Commits)]);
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

/// Un branch eliminato resta dov'è, anche se da quando lo ha visto Talea è andato avanti. Se ne va solo se lì c'è di
/// certo un altro.
#[test]
fn a_deleted_branch_stays_unless_it_is_another_one() {
    let usual = FetchRules::usual("origin");
    let mut before = Learned::default();
    before.note_list();
    for name in ["release/1", "topic", "x90"] {
        before.own(name, Some(id('1').as_commit()));
    }
    let gone = [("main", '9')];
    let found = |name, digit| displaced(&gone, &[(name, digit)], &before, &usual);
    for name in ["release/1", "topic", "never/seen"] {
        assert_eq!(found(name, '2'), [], "{name}");
    }
    if IS_CASE_IGNORED {
        // Il file porta il nome di chi lo ha scritto per ultimo, la cartella quello del primo.
        assert_eq!(found("Topic", '2'), [("Topic", Commits)]);
        assert_eq!(found("Topic", '1'), []);
        assert_eq!(found("Release/1", '2'), []);
    }
    // Uno che nel remoto ha un nome che non è testo, e che git scrive proprio lì.
    let strange = [("main", '9'), ("x\u{fffd}", '2')];
    assert_eq!(
        displaced(&strange, &[("x90", '2')], &before, &usual),
        [("x90", Commits)]
    );
    assert_eq!(displaced(&strange, &[("x90", '1')], &before, &usual), []);
    assert_eq!(displaced(&strange, &[("other", '2')], &before, &usual), []);
}

/// Quello che prima qui c'era, e nel remoto no, non è quello che ci è nato adesso.
#[test]
fn a_new_branch_is_not_the_one_found_here() {
    let usual = FetchRules::usual("origin");
    let mut before = Learned::default();
    before.saw("topic", None);
    let found = |digit| displaced(&[("topic", '2')], &[("topic", digit)], &before, &usual);
    assert_eq!(found('1'), [("topic", Commits)]);
    assert_eq!(found('2'), []);
    // Mai visto: può averlo portato git dal terminale, ed è quello.
    let nothing = Learned::default();
    let found = displaced(&[("topic", '2')], &[("topic", '1')], &nothing, &usual);
    assert_eq!(found, []);
    // Quello che l'altra volta non si era potuto togliere non si sa che cosa sia.
    let mut before = Learned::default();
    before.own("topic", None);
    before.leave_place("topic", None);
    let found = |there| displaced(there, &[("topic", '1')], &before, &usual);
    assert_eq!(found(&[("topic", '2')]), [("topic", Commits)]);
    assert_eq!(found(&[("main", '9')]), [("topic", Commits)]);
}

/// Chi riceve solo `main` ne può aggiornare un altro a mano. E uno arrivato dopo l'elenco, nel remoto può esserci.
#[test]
fn only_what_is_received_is_pruned() {
    let mut rules = FetchRules::usual("origin");
    rules.prunes = true;
    let before = sure_of(&["later", "topic"]);
    let here = [("later", '1'), ("topic", '1')];
    let gone = [("main", '9')];
    assert_eq!(
        displaced(&gone, &here, &before, &rules),
        [("topic", Nothing)]
    );
    rules.receive_only("main");
    assert_eq!(displaced(&gone, &here, &before, &rules), []);
}

/// Due branch che qui si confondono, e un altro programma che continua a scaricarli.
#[test]
fn whoever_was_never_of_anybody_leaves_nothing() {
    if !IS_CASE_IGNORED {
        return;
    }
    let usual = FetchRules::usual("origin");
    let there = [("Fix", '1'), ("fix", '2'), ("main.LOCK", '3')];
    let here = [("Fix", '4'), ("main.LOCK", '4')];
    let mut before = Learned::default();
    // Talea non ha ancora visto nessuno: possono essere qui da mesi.
    let found = displaced(&there, &here, &before, &usual);
    assert_eq!(found, [("Fix", Commits), ("main.LOCK", Commits)]);
    before.note_list();
    let found = displaced(&there, &here, &before, &usual);
    // Il primo lo può aver portato il terminale prima che nascesse l'altro.
    assert_eq!(found, [("Fix", Commits), ("main.LOCK", Nothing)]);
    let other = "fix".to_owned();
    before.leave_out("Fix", talea_core::WhyLeftOut::SameFile { other });
    let found = displaced(&there, &here, &before, &usual);
    assert_eq!(found, [("Fix", Nothing), ("main.LOCK", Nothing)]);
    // Qui era di qualcuno.
    before.own("fix", None);
    let found = displaced(&there, &here[..1], &before, &usual);
    assert_eq!(found, [("Fix", Commits)]);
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
    // `Topic` c'è ancora: proprio lì, o altrove.
    assert_eq!(found(&[("Topic", '2')], '2'), lost);
    assert_eq!(found(&[("Topic", '3')], '2'), lost);
    // È ancora lui, ed è andato avanti: anche se poi è stato eliminato.
    assert_eq!(found(&[("main", '9')], '2'), []);
    assert_eq!(found(&[("topic", '2')], '2'), []);
    assert_eq!(found(&[("topic", '3')], '2'), []);
    // È ancora lì.
    assert_eq!(found(&[("Topic", '2')], '1'), []);
}
