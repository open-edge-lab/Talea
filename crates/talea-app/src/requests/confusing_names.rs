//! Il nome di un branch può averlo scelto uno sconosciuto: qui potrebbe indicare anche altro.

use talea_git::folded;

/// Vero se dal terminale un nome vuol dire già qualcosa, per chiunque: la testa, lo stash, l'inizio di un commit, o un
/// riferimento scritto per intero.
pub fn has_a_meaning(name: &str) -> bool {
    /// Le cifre con cui git comincia ad accettare l'inizio di un identificatore.
    const FEWEST_DIGITS: usize = 4;
    let name = name.to_ascii_lowercase();
    let is_commit = name.len() >= FEWEST_DIGITS && name.bytes().all(|it| it.is_ascii_hexdigit());
    // `HEAD`, `FETCH_HEAD` e simili sono file fra i dati di git.
    let is_head = name == "head" || name.ends_with("_head");
    let folder = name.split_once('/').map(|(folder, _)| folder);
    let is_whole = folder.is_some_and(|it| ["refs", "heads", "tags", "remotes"].contains(&it));
    is_commit || is_head || is_whole || ["stash", "auto_merge"].contains(&name.as_str())
}

/// Vero se per questo sistema due nomi sono lo stesso, o lo è una delle cartelle in cui stanno, ma sono scritti in modo
/// diverso. O se dove uno è un branch l'altro ha una cartella.
pub fn is_another_way_to_write(one: &str, other: &str) -> bool {
    let parts = one.split('/').zip(other.split('/'));
    let mut alike = parts.take_while(|(one, other)| folded(one) == folded(other));
    if alike.any(|(one, other)| one != other) {
        return true;
    }
    let is_folder =
        |name: &str, inside: &str| folded(inside).starts_with(&format!("{}/", folded(name)));
    is_folder(one, other) || is_folder(other, one)
}

#[cfg(test)]
mod tests {
    use super::{has_a_meaning, is_another_way_to_write};

    #[test]
    fn names_that_git_already_uses_are_noticed() {
        for name in [
            "HEAD",
            "head",
            "FETCH_HEAD",
            "stash",
            "1a2b3c4",
            "beef",
            "heads/main",
            "refs/x",
            "remotes/origin/main",
            "tags/v1",
        ] {
            assert!(has_a_meaning(name), "{name}");
        }
        for name in [
            "main",
            "overhead",
            "fix/head",
            "bad",
            "stash/x",
            "feature/heads",
            "1a2b3c4-fix",
        ] {
            assert!(!has_a_meaning(name), "{name}");
        }
    }

    #[test]
    fn names_that_the_system_confuses_are_noticed() {
        for (one, other) in [("main", "main/x"), ("team/app", "team")] {
            assert!(is_another_way_to_write(one, other), "{one} {other}");
        }
        for (one, other) in [("main", "main"), ("main", "mainly"), ("a/b", "a/c")] {
            assert!(!is_another_way_to_write(one, other), "{one} {other}");
        }
        let is_confused = cfg!(any(windows, target_os = "macos"));
        for (one, other) in [("main", "Main"), ("feature/one", "Feature/two")] {
            assert_eq!(is_another_way_to_write(one, other), is_confused);
        }
    }
}
