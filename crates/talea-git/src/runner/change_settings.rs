//! Opzioni e ambiente di ogni comando che modifica un repository.
//!
//! Hook, filtri e firme partono, perché l'utente li ha visti e approvati. Qui si chiudono le strade da cui
//! partirebbe altro, senza comparire fra ciò che gli è stato mostrato.

use std::ffi::OsString;

pub const OPTIONS: &[&str] = &[
    "--no-pager",
    "-c",
    "color.ui=false",
    // Meglio chiedere nome ed email che ricavarli dal nome del PC.
    "-c",
    "user.useConfigOnly=true",
    // Un repository dentro al repository ha una configurazione sua, con altri programmi. E riportandolo a
    // un altro commit git scarterebbe le modifiche che contiene, di cui Talea non ha una copia.
    "-c",
    "submodule.recurse=false",
    "-c",
    "status.submoduleSummary=false",
    // Preparando un messaggio che nessuno leggerà, git mostrerebbe anche lo stato di quei repository.
    "-c",
    "commit.status=false",
    // Con un a capo aggiungerebbe un passo a un rebase: per esempio un comando da eseguire.
    "-c",
    "rebase.instructionFormat=",
    // Su Windows e macOS alcuni nomi, come `git~1`, portano fra i dati di git: in un commit basterebbero a
    // installare un hook.
    "-c",
    "core.protectNTFS=true",
    "-c",
    "core.protectHFS=true",
];

/// Il riordino può durare minuti: non deve ritardare un commit. Manca solo al comando che lo chiede.
pub const WITHOUT_MAINTENANCE: &[&str] = &["-c", "gc.auto=0", "-c", "maintenance.auto=false"];

pub const VARIABLES: &[(&str, &str)] = &[
    // I messaggi vengono riconosciuti dal testo, quindi servono in inglese. Il resto della lingua non
    // cambia, perché la ricevono anche gli hook.
    ("LANGUAGE", "en"),
    ("GIT_TERMINAL_PROMPT", "0"),
    // Un comando che non fa nulla e riesce: i messaggi proposti da git vanno bene come sono.
    ("GIT_EDITOR", ":"),
    ("GIT_SEQUENCE_EDITOR", ":"),
    // In un clone parziale git scarica da sé ciò che manca, da un indirizzo scelto dal repository: con
    // altri protocolli quell'indirizzo può essere un comando.
    ("GIT_ALLOW_PROTOCOL", "file:git:http:https:ssh"),
];

/// Vero per i comandi che non possono avviare altro che hook, filtri e `core.fsmonitor`, tutti programmi che
/// si riescono a spegnere. Gli altri possono firmare, o unire due versioni di un file con un programma scelto
/// dal repository: con delle impostazioni che l'utente non ha approvato non partono.
pub fn can_be_silenced(command: &str, arguments: &[OsString]) -> bool {
    let first = arguments.first().and_then(|argument| argument.to_str());
    match command {
        "add" | "branch" | "checkout-index" | "commit-tree" | "config" | "hash-object"
        | "read-tree" | "reset" | "restore" | "symbolic-ref" | "update-index" | "update-ref"
        | "write-tree" => true,
        "am" | "cherry-pick" | "merge" | "rebase" | "revert" => first == Some("--quit"),
        "remote" => matches!(
            first,
            Some("add" | "rename" | "set-branches" | "set-head" | "set-url" | "remove")
        ),
        "stash" => matches!(first, Some("drop" | "store")),
        "worktree" => first == Some("remove"),
        _ => false,
    }
}
