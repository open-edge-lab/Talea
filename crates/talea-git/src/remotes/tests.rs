use super::{Remotes, remotes_in, writes_branches};
use crate::settings::Setting;

fn written(settings: &[(&str, &str)]) -> Vec<Setting> {
    let settings = settings.iter().map(|(key, value)| Setting {
        key: (*key).to_owned(),
        value: (*value).to_owned(),
        is_from_repository: true,
    });
    settings.collect()
}

#[test]
fn remotes_are_read_without_their_passwords() {
    let settings = written(&[
        ("remote.origin.url", "https://me:secret@example.com/a.git"),
        ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
        ("remote.origin.url", "https://second.example.com/a.git"),
        ("remote.a.b/c.url", "git@example.com:a.git"),
        ("remote.a.b/c.pushurl", "/srv/a.git"),
        ("remote.a.b/c.fetch", "+refs/*:refs/*"),
        ("remote.only-rules.fetch", "+refs/heads/*:refs/x/*"),
        ("remote.gone.url", "https://gone.example.com"),
        ("remote.gone.url", ""),
        ("remote.pushdefault", "origin"),
    ]);
    let described = |can_clear: bool| {
        let remotes = remotes_in(&settings, can_clear).into_iter().map(|remote| {
            let sends_to = remote.sends_to.join(" ");
            format!(
                "{} {} [{sends_to}] {}",
                remote.name, remote.url, remote.updates_branches
            )
        });
        remotes.collect::<Vec<_>>()
    };
    let known = [
        "a.b/c git@example.com:a.git [/srv/a.git] true",
        "origin https://***@example.com/a.git [https://***@example.com/a.git https://second.example.com/a.git] false",
    ];
    assert_eq!(described(true), known);
    // Prima della 2.46 git usava anche quelli cancellati.
    let gone = "gone https://gone.example.com [https://gone.example.com] false";
    assert_eq!(described(false), [known[0], gone, known[1]]);
}

/// Con due password diverse gli indirizzi si mostrano uguali.
#[test]
fn sending_elsewhere_is_told_by_the_real_addresses() {
    let url = "https://me:one@example.com/a.git";
    for (more, is_elsewhere) in [
        (None, false),
        (Some(("remote.origin.pushurl", url)), false),
        (
            Some(("remote.origin.pushurl", "https://me:two@example.com/a.git")),
            true,
        ),
        (
            Some(("remote.origin.url", "https://example.org/a.git")),
            true,
        ),
    ] {
        let first = ("remote.origin.url", url);
        let settings: Vec<_> = [first].into_iter().chain(more).collect();
        let [remote] = remotes_in(&written(&settings), true).try_into().unwrap();
        assert_eq!(remote.sends_elsewhere, is_elsewhere, "{more:?}");
    }
}

#[test]
fn only_what_arrives_apart_leaves_the_branches_alone() {
    for (rule, is_writing) in [
        ("+refs/heads/*:refs/remotes/origin/*", false),
        ("refs/heads/main", false),
        ("refs/heads/main:", false),
        ("+refs/*:refs/*", true),
        ("refs/heads/a:heads/a", true),
        ("+refs/tags/*:refs/tags/*", true),
    ] {
        assert_eq!(writes_branches(rule), is_writing, "{rule}");
    }
}

#[test]
fn the_current_remote_is_the_one_git_would_use() {
    let known = |names: &[&str], current: Option<&str>| {
        let keys = names.iter().map(|name| format!("remote.{name}.url"));
        let keys: Vec<_> = keys.collect();
        let settings: Vec<_> = keys.iter().map(|key| (key.as_str(), "a.git")).collect();
        let remotes = Remotes {
            all: remotes_in(&written(&settings), true),
            current: current.map(str::to_owned),
            sending: Some("fork".to_owned()),
        };
        let name = |remote: &talea_core::Remote| remote.name.clone();
        if names.contains(&"fork") {
            assert_eq!(remotes.for_sending().map(name).unwrap(), "fork");
        } else {
            assert_eq!(remotes.for_sending(), remotes.current());
        }
        remotes.current().map(name)
    };
    assert_eq!(known(&["origin", "fork"], Some("fork")).unwrap(), "fork");
    assert_eq!(known(&["origin", "fork"], Some(".")).unwrap(), "origin");
    assert_eq!(known(&["fork"], None).unwrap(), "fork");
    assert_eq!(known(&["a", "b"], None), None);
    assert_eq!(known(&[], Some("origin")), None);
}
