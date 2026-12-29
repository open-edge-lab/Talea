use talea_core::ServerAddress;

use super::{AccountPlace, Keychains, is_openssh, would_expose_account};
use crate::settings::Setting;

fn place(host: &str) -> AccountPlace {
    AccountPlace::new("https", host, None).unwrap()
}

#[test]
fn a_deceptive_address_is_not_a_place() {
    for host in [
        "",
        "github.com/x@evil.example",
        "github.com\\x",
        "github.com evil.example",
        "github.com'",
        "github.com\u{1b}[2K",
        "github.com%2Fx",
    ] {
        assert_eq!(AccountPlace::new("https", host, None), None, "{host:?}");
    }
    assert_eq!(AccountPlace::new("ssh", "github.com", None), None);
    assert_eq!(AccountPlace::new("https", "a.b", Some("x\ny")), None);
    let one = AccountPlace::new("https", "a.b", Some("team/one.git")).unwrap();
    assert_eq!(one.server(), "a.b/team/one.git");
    assert_eq!(place("[::1]:8443").server(), "[::1]:8443");
}

/// La porta di sempre e il punto in fondo al nome non cambiano server. Tutto il resto sì.
#[test]
fn the_same_server_can_be_written_in_more_ways() {
    let github = ServerAddress::parse("https://github.com").unwrap();
    for host in [
        "github.com",
        "GitHub.com",
        "github.com:443",
        "github.com.",
        "github.com.:443",
    ] {
        assert!(place(host).is_at(&github), "{host}");
    }
    for host in [
        "github.com:8443",
        "github.com..",
        "gist.github.com",
        "github.co",
        "github.com.x",
    ] {
        assert!(!place(host).is_at(&github), "{host}");
    }
    let plain = AccountPlace::new("http", "github.com", None).unwrap();
    assert!(!plain.is_at(&github));
    let other = ServerAddress::parse("https://example.com:8443").unwrap();
    assert!(place("example.com:8443").is_at(&other) && !place("example.com").is_at(&other));
}

#[test]
fn a_password_is_exposed_only_on_a_plain_network() {
    let is_exposed = |protocol, host| {
        let place = AccountPlace::new(protocol, host, None);
        place.unwrap().is_exposed()
    };
    assert!(is_exposed("http", "example.com"));
    assert!(is_exposed("http", "localhost.example.com:80"));
    for (protocol, host) in [
        ("https", "example.com"),
        ("http", "localhost:3000"),
        ("http", "127.0.0.1:3000"),
        ("http", "[::1]:3000"),
    ] {
        assert!(!is_exposed(protocol, host), "{protocol}://{host}");
    }
}

#[test]
fn talea_knows_when_a_password_would_be_seen_by_others() {
    for url in [
        "http://example.com/a.git",
        "http://me@example.com:8080/a.git",
        // Non si capisce dove porti.
        "http://ex\u{e4}mple.com/a.git",
    ] {
        assert!(would_expose_account(url), "{url}");
    }
    for url in [
        "https://example.com/a.git",
        "http://localhost:3000/a.git",
        "http://127.0.0.1/a.git",
        "ssh://git@example.com/a.git",
        "git@example.com:a.git",
        "../a.git",
    ] {
        assert!(!would_expose_account(url), "{url}");
    }
}

#[test]
fn every_server_can_have_its_own_keychain() {
    let keychains = |values: &[(&str, &str)]| {
        let settings = values.iter().map(|(key, value)| Setting {
            key: (*key).to_owned(),
            value: (*value).to_owned(),
            is_from_repository: false,
        });
        Keychains::among(&settings.collect::<Vec<_>>())
    };
    assert!(!keychains(&[]).include(&place("a.b")));
    assert!(keychains(&[("credential.helper", "manager")]).include(&place("a.b")));
    let removed = [("credential.helper", "manager"), ("credential.helper", "")];
    assert!(!keychains(&removed).include(&place("a.b")));

    // Tolto per un server solo.
    let without = [
        ("credential.helper", "manager"),
        ("credential.https://a.b.helper", ""),
    ];
    assert!(!keychains(&without).include(&place("a.b")));
    assert!(keychains(&without).include(&place("c.d")));

    let special = [("credential.https://*.b.helper", "store")];
    assert!(keychains(&special).include(&place("a.b")));
    assert!(!keychains(&special).include(&place("a.b.c")));
    assert!(!keychains(&special).include(&place("a.c")));
    let plain = AccountPlace::new("http", "a.b", None).unwrap();
    assert!(!keychains(&special).include(&plain));
}

#[test]
fn only_openssh_understands_the_option() {
    for command in [
        "ssh",
        "ssh -i key",
        "\"C:/Program Files/OpenSSH/ssh.exe\" -4",
        "'/usr/bin/ssh'",
    ] {
        assert!(is_openssh(command), "{command}");
    }
    for command in [
        "",
        "plink",
        "tortoiseplink.exe -P 22",
        "/opt/ssh-wrapper.sh",
    ] {
        assert!(!is_openssh(command), "{command}");
    }
}
