//! Impostazioni con cui la configurazione di git indica dei programmi.

use super::split;

/// Nome del filtro a cui appartiene un'impostazione `filter.<nome>.…`.
pub fn filter_name(key: &str) -> Option<&str> {
    match split(key) {
        ("filter", Some(name), _) => Some(name),
        _ => None,
    }
}

/// Nome di un hook definito nella configurazione, con `hook.<nome>.command`.
pub fn hook_name(key: &str) -> Option<&str> {
    match split(key) {
        ("hook", Some(name), "command") => Some(name),
        _ => None,
    }
}

/// Nome del programma con cui unire certi file, definito con `merge.<nome>.driver`.
pub fn merge_driver(key: &str) -> Option<&str> {
    match split(key) {
        ("merge", Some(name), "driver") => Some(name),
        _ => None,
    }
}

/// Vero se per unire due branch git si serve di altri comandi, invece di fare tutto da sé.
pub fn delegates_merges(key: &str, value: &str) -> bool {
    match split(key) {
        ("pull", None, "twohead") => !["ort", "recursive"].contains(&value),
        ("branch", Some(_), "mergeoptions") => true,
        _ => false,
    }
}

/// Vero se git può avviare ciò che l'impostazione indica mentre lavora su un repository. Editor, pager
/// e strumenti che partono solo se l'utente li chiama non contano.
pub fn names_a_program(key: &str, value: &str) -> bool {
    let (section, subsection, name) = split(key);
    let extension = subsection.map(str::to_ascii_lowercase).unwrap_or_default();
    match (section, subsection.is_some(), name) {
        ("filter", true, "clean" | "smudge" | "process")
        | ("hook", true, "command")
        | ("merge", true, "driver")
        | ("diff", true, "command" | "textconv")
        | ("diff", false, "external")
        | ("gpg", _, "program")
        | ("gpg", true, "defaultkeycommand")
        | (
            "core",
            false,
            "hookspath" | "sshcommand" | "askpass" | "gitproxy" | "alternaterefscommand",
        )
        | ("credential", _, "helper")
        | ("remote", true, "uploadpack" | "receivepack" | "vcs")
        | ("gc", false, "recentobjectshook") => true,
        // Una strategia di merge, un protocollo o un helper che git non conosce si cercano anche fra gli
        // alias, che possono essere un comando.
        ("alias", _, _) => is_reachable_alias(subsection.unwrap_or(name)),
        // Acceso e spento indicano il servizio interno di git, tutto il resto un programma.
        ("core", false, "fsmonitor") => !is_yes_or_no(value),
        ("submodule", true, "update") => value.starts_with('!'),
        // Le "estensioni" di Git LFS e i programmi con cui trasferisce i file.
        ("lfs", true, "clean" | "smudge" | "process") => extension.starts_with("extension."),
        ("lfs", true, "path") => extension.starts_with("customtransfer."),
        _ => false,
    }
}

/// Vero se con un valore vuoto git non avvia nulla, e l'utente non ha nulla da guardare.
///
/// Non vale per tutte: con `remote.<nome>.uploadpack` vuoto resta l'indirizzo del remoto, e git esegue il file che si
/// trova lì.
pub fn is_off_when_empty(key: &str) -> bool {
    matches!(
        split(key),
        ("credential", _, "helper")
            | ("filter", Some(_), "clean" | "smudge" | "process")
            | ("core", None, "askpass" | "fsmonitor")
    )
}

/// Vero per gli alias che git può usare da sé. Gli altri li chiama solo l'utente.
fn is_reachable_alias(name: &str) -> bool {
    let prefixes = ["merge-", "remote-", "credential-"];
    prefixes.iter().any(|prefix| name.starts_with(prefix))
}

fn is_yes_or_no(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let words = ["", "true", "false", "yes", "no", "on", "off"];
    words.contains(&value.as_str()) || value.parse::<i64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::{delegates_merges, filter_name, hook_name, names_a_program};

    #[test]
    fn filters_can_have_any_name() {
        assert_eq!(filter_name("filter.lfs.clean"), Some("lfs"));
        let tricky = "filter.with.dots=and equals.smudge";
        assert_eq!(filter_name(tricky), Some("with.dots=and equals"));
        assert_eq!(filter_name("lfs.extension.evil.clean"), None);
        assert_eq!(hook_name("hook.Lint.all.command"), Some("Lint.all"));
        assert_eq!(hook_name("hook.lint.event"), None);
    }

    #[test]
    fn merges_are_delegated_only_on_request() {
        assert!(delegates_merges("pull.twohead", "resolve"));
        assert!(delegates_merges("branch.main.mergeoptions", "-s resolve"));
        for (key, value) in [("pull.twohead", "ort"), ("pull.rebase", "true")] {
            assert!(!delegates_merges(key, value), "{key} = {value}");
        }
    }

    #[test]
    fn programs_are_told_apart_from_other_settings() {
        for (key, value) in [
            ("core.hookspath", ".husky/_"),
            ("core.fsmonitor", ".git/hooks/fsmonitor-watchman"),
            ("hook.lint.command", "npm run lint"),
            ("gpg.program", "gpg2"),
            ("gpg.ssh.program", "op-ssh-sign"),
            ("merge.lockfile.driver", "npx merge %A"),
            ("credential.https://example.com.helper", "store"),
            ("submodule.x.update", "!evil"),
            ("alias.merge-anything", "!evil"),
            ("alias.remote-anything.command", "!evil"),
        ] {
            assert!(names_a_program(key, value), "{key}");
        }
        for (key, value) in [
            ("core.fsmonitor", "true"),
            ("core.fsmonitor", "0"),
            ("hook.lint.event", "pre-commit"),
            ("merge.tool", "vscode"),
            ("submodule.x.update", "rebase"),
            ("alias.co", "!evil"),
            ("core.editor", "vim"),
            ("lfs.url", "https://example.com"),
            ("malformed", ""),
        ] {
            assert!(!names_a_program(key, value), "{key} {value}");
        }
    }
}
