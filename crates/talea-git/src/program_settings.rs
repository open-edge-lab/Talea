//! Impostazioni con cui la configurazione di git indica dei programmi.

use talea_core::RepositoryLayout;

use crate::error::GitError;
use crate::runner::Git;

const COMMAND: &str = "config";

/// Impostazione che indica un programma da avviare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProgramSetting {
    pub key: String,
    pub value: String,
    pub is_from_repository: bool,
}

/// Nome del filtro a cui appartiene un'impostazione `filter.<nome>.…`.
pub fn filter_name(key: &str) -> Option<&str> {
    match split(key) {
        ("filter", Some(name), _) => Some(name),
        _ => None,
    }
}

/// Impostazioni che indicano un programma, nell'ordine in cui git le considera: vale l'ultima.
pub async fn read_program_settings(
    git: &Git,
    repository: &RepositoryLayout,
) -> Result<Vec<ProgramSetting>, GitError> {
    let output = git
        .reading(repository, COMMAND, ["--list", "--show-scope", "-z"])
        .output()
        .await?;
    parse(&output).ok_or_else(|| GitError::InvalidOutput {
        command: COMMAND,
        // Un programma che non si può nominare non si potrebbe spegnere né mostrare all'utente.
        reason: "a program has a name that is not valid UTF-8".to_owned(),
    })
}

/// Per ogni impostazione git scrive da dove viene, uno zero, il nome, un a capo, il valore e uno zero.
fn parse(output: &[u8]) -> Option<Vec<ProgramSetting>> {
    let mut fields = output.split(|byte| *byte == 0);
    let mut settings = Vec::new();
    while let (Some(scope), Some(entry)) = (fields.next(), fields.next()) {
        let mut parts = entry.splitn(2, |byte| *byte == b'\n');
        let key = String::from_utf8_lossy(parts.next()?);
        let value = String::from_utf8_lossy(parts.next().unwrap_or_default());
        // Le impostazioni del comando sono quelle con cui Talea protegge le letture.
        if scope == b"command" || !names_a_program(&key, &value) {
            continue;
        }
        if key.contains(char::REPLACEMENT_CHARACTER) {
            return None;
        }
        settings.push(ProgramSetting {
            key: key.into_owned(),
            value: value.into_owned(),
            is_from_repository: matches!(scope, b"local" | b"worktree"),
        });
    }
    Some(settings)
}

/// Vero se git può avviare ciò che l'impostazione indica mentre lavora su un repository. Editor, pager
/// e strumenti che partono solo se l'utente li chiama non contano.
fn names_a_program(key: &str, value: &str) -> bool {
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
        // Acceso e spento indicano il servizio interno di git, tutto il resto un programma.
        ("core", false, "fsmonitor") => !is_yes_or_no(value),
        ("submodule", true, "update") => value.starts_with('!'),
        // Le "estensioni" di Git LFS e i programmi con cui trasferisce i file.
        ("lfs", true, "clean" | "smudge" | "process") => extension.starts_with("extension."),
        ("lfs", true, "path") => extension.starts_with("customtransfer."),
        _ => false,
    }
}

/// Divide `sezione.sottosezione.nome`. La sottosezione può contenere punti, o mancare.
fn split(key: &str) -> (&str, Option<&str>, &str) {
    let (section, rest) = key.split_once('.').unwrap_or((key, ""));
    match rest.rsplit_once('.') {
        Some((subsection, name)) => (section, Some(subsection), name),
        None => (section, None, rest),
    }
}

fn is_yes_or_no(value: &str) -> bool {
    let value = value.to_ascii_lowercase();
    let words = ["", "true", "false", "yes", "no", "on", "off"];
    words.contains(&value.as_str()) || value.parse::<i64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::{ProgramSetting, filter_name, names_a_program, parse};

    #[test]
    fn only_settings_that_name_a_program_are_kept() {
        let output = b"system\0filter.lfs.clean\ngit-lfs clean -- %f\0global\0user.name\nZo\xeb\0\
            local\0core.bare\nfalse\0local\0filter.harmless.required\0\
            local\0filter.with.dots=and equals.smudge\nfirst\nsecond\0\
            worktree\0lfs.extension.evil.clean\nevil\0command\0core.hookspath\nC:/git.exe\0";

        let settings = parse(output).unwrap();

        let expected = [
            ("filter.lfs.clean", "git-lfs clean -- %f", false),
            ("filter.with.dots=and equals.smudge", "first\nsecond", true),
            ("lfs.extension.evil.clean", "evil", true),
        ];
        let expected = expected.map(|(key, value, is_from_repository)| ProgramSetting {
            key: key.to_owned(),
            value: value.to_owned(),
            is_from_repository,
        });
        assert_eq!(settings, expected);
        let names = settings
            .iter()
            .filter_map(|setting| filter_name(&setting.key));
        let names: Vec<_> = names.collect();
        assert_eq!(names, ["lfs", "with.dots=and equals"]);
    }

    #[test]
    fn a_program_whose_name_cannot_be_read_is_refused() {
        for hidden in [
            b"local\0filter.\xff.clean\nevil\0".as_slice(),
            b"local\0hook.\xff.command\nevil\0",
        ] {
            assert_eq!(parse(hidden), None);
        }
        let harmless = parse(b"local\0branch.\xff.remote\norigin\0");
        assert_eq!(harmless, Some(Vec::new()));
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
