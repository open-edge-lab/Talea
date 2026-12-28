use super::{RemoteAddress, WrittenAccount, has_clear_server, is_misread_by_git, local_folder_in};
use crate::SecretText;

#[test]
fn an_address_is_never_an_option_or_a_program() {
    for address in [
        "https://github.com/team/app.git",
        "git@github.com:team/app.git",
        "ssh://git@[::1]:2222/app.git",
        "[::1]:app.git",
        "file:///srv/app.git",
        r"C:\Projects\app.git",
        "../app",
        " https://example.com/a.git\t",
    ] {
        let parsed = RemoteAddress::parse(address);
        assert_eq!(parsed.unwrap().as_str(), address.trim());
    }
    for address in [
        "",
        "  ",
        "-upload-pack=touch marker",
        " --exec=x",
        "ext::sh -c touch% marker",
        "fd::7",
        "::x",
        "git-remote-x::y",
        "https://example.com/a\nurl = b",
    ] {
        assert!(RemoteAddress::parse(address).is_none(), "{address}");
    }
}

#[test]
fn a_password_is_never_written() {
    let address = RemoteAddress::parse("https://me:secret@example.com").unwrap();
    assert!(!format!("{address:?}").contains("secret"));
}

#[test]
fn a_password_in_an_address_is_kept_apart() {
    let account = |host: &str, user: &str, password: &str| {
        Some(WrittenAccount {
            protocol: "https".to_owned(),
            host: host.to_owned(),
            user: user.to_owned(),
            password: SecretText::new(password),
        })
    };
    for (written, left, expected) in [
        (
            "https://me:se%40cret%3a@example.com:8443/a.git",
            "https://me@example.com:8443/a.git",
            account("example.com:8443", "me", "se@cret:"),
        ),
        (
            "https://me:se/cret@example.com/@team/a.git",
            "https://me@example.com/@team/a.git",
            account("example.com", "me", "se/cret"),
        ),
        (
            "https://:token@example.com/a.git",
            "https://example.com/a.git",
            None,
        ),
        (
            "ssh://git:x@example.com/a.git",
            "ssh://git@example.com/a.git",
            None,
        ),
        (
            "https://token@example.com/a",
            "https://token@example.com/a",
            None,
        ),
        (
            "https://example.com:80/a@b",
            "https://example.com:80/a@b",
            None,
        ),
        ("https://[::1]:80/a@b.c", "https://[::1]:80/a@b.c", None),
        ("git@example.com:a:b@c", "git@example.com:a:b@c", None),
        ("../a:b@c", "../a:b@c", None),
    ] {
        let (address, account) = RemoteAddress::parse(written).unwrap().without_password();
        assert_eq!(address.as_str(), left);
        assert_eq!(account, expected, "{written}");
    }
}

#[test]
fn a_folder_of_this_computer_is_told_from_a_server() {
    for (address, folder) in [
        ("/srv/app.git", Some("/srv/app.git")),
        ("../app", Some("../app")),
        ("./a:b", Some("./a:b")),
        ("app", Some("app")),
        ("file:///srv/my%20app", Some("/srv/my app")),
        ("file:///srv/%+5%00%2", Some("/srv/%+5%00%2")),
        (
            "file://server/srv/app",
            Some(if cfg!(windows) {
                "//server/srv/app"
            } else {
                "/srv/app"
            }),
        ),
        ("//server/app", Some("//server/app")),
        ("https://example.com/a", None),
        ("ssh://localhost/srv/app", None),
        ("me@example.com:srv/app", None),
        ("example:app", None),
        ("[::1]:app", None),
    ] {
        assert_eq!(local_folder_in(address).as_deref(), folder, "{address}");
    }
}

#[cfg(windows)]
#[test]
fn a_drive_is_not_a_server() {
    for (address, folder) in [
        (r"C:\app", r"C:\app"),
        ("c:/app", "c:/app"),
        ("file:///C:/app", "C:/app"),
        ("file://C:/app", "C:/app"),
        (r"\\server\app", r"\\server\app"),
    ] {
        assert_eq!(local_folder_in(address).as_deref(), Some(folder));
    }
}

/// Le regole sono quelle di git: vedi `parse_connect_url` e `host_end` in `connect.c`.
#[test]
fn a_server_is_clear_when_nobody_can_take_it_for_another() {
    for address in [
        "https://github.com/team/app.git",
        "https://me:se%2Fcret@example.com:8443/a?b",
        "https://token@example.com/a@b",
        "ssh://git@example.com:2222/~me/app.git",
        "ssh://[::1]:22/app",
        "git@example.com:team/app.git",
        "me@[::1]:app",
        "[::1]:app",
        "example:~/a:b@c",
        "../app",
        "file:///srv/my%20app",
    ] {
        assert!(has_clear_server(address), "{address}");
    }
    for address in [
        "ssh://evil.example:%32%32/@github.com/a.git",
        "ssh://evil.example:22%2F@github.com/a.git",
        "ssh://a:b@[evil.example]@github.com/a.git",
        "ssh://a@b@example.com/a.git",
        "ssh://me:secret@example.com/a.git",
        "ssh://example.com:team/app.git",
        "https://example.com%2F/a.git",
        "https://g\u{456}thub.com/a.git",
        "git@g\u{456}thub.com:a.git",
        "Enter passphrase for key 'x'@evil.example:a.git",
        "evil.example:x://github.com/a.git",
        "ssh:///app.git",
        "ssh://git@github.com/team@[evil.example]/app.git",
        "ssh://git@github.com/team/app%40%5B%65vil.example%5D/app.git",
        "git@github.com:team@[evil.example]x:app.git",
    ] {
        assert!(!has_clear_server(address), "{address}");
    }
}

/// Anche di una cartella git terrebbe solo ciò che segue la parentesi.
#[test]
fn a_folder_that_git_would_look_for_elsewhere_is_recognised() {
    for address in [
        "/allowed/x@[y]/home/me/private",
        "file:///allowed@%5Bx]/home/me/private",
        "file://[x]/home/me/private",
        "file:///srv/%FFx",
        "[x]/../../private",
    ] {
        assert!(is_misread_by_git(address), "{address}");
        assert!(!has_clear_server(address), "{address}");
    }
    for address in [
        "/srv/[old]/app.git",
        "me@[::1]:app",
        "ssh://me:x@[::1]:22/app",
        "https://example.com/a@[b]",
        "[::1]:app",
    ] {
        assert!(!is_misread_by_git(address), "{address}");
    }
}
