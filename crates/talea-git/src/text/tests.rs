use super::{parse_time, shorten, without_passwords, without_terminal_codes};

#[test]
fn impossible_dates_become_the_first_one() {
    assert_eq!(parse_time("1700000000"), 1_700_000_000);
    for wrong in ["", "-1", "9999999999999", "99999999999999999999", "x"] {
        assert_eq!(parse_time(wrong), 0, "{wrong:?}");
    }
}

#[test]
fn text_is_cut_between_two_characters() {
    let mut text = "però 🌱".to_owned();
    shorten(&mut text, 8);
    assert_eq!(text, "però ");
    shorten(&mut text, 100);
    assert_eq!(text, "però ");
}

#[test]
fn colors_are_removed_and_text_is_kept() {
    let colored = "\u{1b}[31;1m✖ 2 errors\u{1b}[0m in [src]\u{1b}[K\n\u{1b}[?25hdone";
    assert_eq!(without_terminal_codes(colored), "✖ 2 errors in [src]\ndone");
    let titled = "a\u{1b}]0;title\u{7}b\u{1b}(Bc";
    assert_eq!(without_terminal_codes(titled), "abBc");
    assert_eq!(without_terminal_codes("cut \u{1b}[3"), "cut ");
}

#[test]
fn passwords_and_tokens_are_hidden() {
    for (text, safe) in [
        (
            "https://me:secret@example.com/a.git",
            "https://***@example.com/a.git",
        ),
        (
            "https://ghp_token@example.com/a",
            "https://***@example.com/a",
        ),
        ("https://me:p@ss@example.com", "https://***@example.com"),
        (
            "'https://me:it's\\\"<>@example.com'",
            "'https://***@example.com'",
        ),
        ("ssh://git@example.com/a.git", "ssh://git@example.com/a.git"),
        ("ssh://git:secret@example.com/a", "ssh://***@example.com/a"),
        ("https://example.com/@me", "https://example.com/@me"),
        ("git@example.com:me/a.git", "git@example.com:me/a.git"),
        (
            "unable to access 'https://a:b@c/': 403, see http://x:y@z",
            "unable to access 'https://***@c/': 403, see http://***@z",
        ),
        // Incollata così com'è, senza scrivere la barra come `%2F`.
        (
            "https://me:sec/ret@example.com/@team",
            "https://***@example.com/@team",
        ),
        (
            "'https://example.com/a.git?private_token=secret': 403",
            "'https://example.com/a.git?***': 403",
        ),
        (
            "https://example.com:8443/a@b",
            "https://example.com:8443/a@b",
        ),
        (
            "is it https://example.com/a?",
            "is it https://example.com/a?",
        ),
        (
            "'ssh://git:secret@example.com' and 'https://token@example.com'",
            "'ssh://***@example.com' and 'https://***@example.com'",
        ),
        ("topic", "topic"),
        ("://", "://"),
    ] {
        assert_eq!(without_passwords(text), safe);
    }
}

/// Chi prepara un repository può scrivere un indirizzo in cui, togliendo ciò che sembra una password, resterebbe un server
/// che non è quello vero.
#[test]
fn the_real_server_is_never_hidden() {
    for address in [
        "git://evil.example:%39%34%31%38/@github.com/team/app.git",
        "ssh://evil.example:%32%32/@github.com/team/app.git",
        "ssh://evil.example:22%2F@github.com/team/app.git",
        "ssh://a:b@[evil.example]@github.com/team/app.git",
        "ssh://github.com?x@evil.example/team/app.git",
        "ssh://github.com:x?@evil.example/team/app.git",
    ] {
        assert_eq!(without_passwords(address), address);
    }
}

/// Per ogni inizio di indirizzo si cercava una chiocciola fino in fondo, e per ognuna di nuovo il server.
#[test]
fn a_text_made_to_waste_time_is_read_at_once() {
    let text = format!("{}/{}", "://:x".repeat(26_000), "@".repeat(130_000));
    let start = std::time::Instant::now();
    assert!(without_passwords(&text).len() <= text.len());
    assert!(start.elapsed() < std::time::Duration::from_secs(5));
}
