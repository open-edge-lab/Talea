//! Come l'utente vuole unire in un certo branch (`branch.<nome>.mergeOptions`).

use talea_core::Head;

use crate::settings::Setting;

/// Vero se fra le opzioni che ha scelto ce n'è una che cambia il risultato: una strategia, o un'opzione per lei. Le altre,
/// come `--log` o `--signoff`, le applica git al commit.
pub fn chooses_strategy(settings: &[Setting], head: &Head) -> bool {
    let Head::Branch { name, .. } = head else {
        return false;
    };
    let key = format!("branch.{name}.mergeoptions");
    let options = settings.iter().rfind(|setting| setting.key == key);
    let mut options = options
        .into_iter()
        .flat_map(|setting| setting.value.split_whitespace());
    // Nel dubbio sì. Le opzioni di una lettera si possono scrivere insieme, e quelle lunghe si possono abbreviare.
    options.any(|option| match option.strip_prefix("--") {
        Some(long) => long.starts_with("str"),
        None => option.starts_with('-') && option.contains(['s', 'X']),
    })
}

#[cfg(test)]
mod tests {
    use talea_core::{CommitId, Head};

    use super::chooses_strategy;
    use crate::settings::Setting;

    #[test]
    fn only_some_options_change_the_result() {
        let head = Head::Branch {
            name: "main".to_owned(),
            commit: CommitId::parse(&"a1".repeat(20)).unwrap(),
        };
        let chooses = |branch: &str, value: &str| {
            let setting = Setting {
                key: format!("branch.{branch}.mergeoptions"),
                value: value.to_owned(),
                is_from_repository: true,
            };
            chooses_strategy(&[setting], &head)
        };
        for value in [
            "-s ours",
            "-X theirs",
            "-Xours",
            "--strategy=resolve",
            "--strat ours",
        ] {
            assert!(chooses("main", value), "{value}");
            assert!(!chooses("topic", value), "{value}");
        }
        for value in ["", "--log", "--signoff --no-verify", "-S", "--no-ff"] {
            assert!(!chooses("main", value), "{value}");
        }
    }
}
