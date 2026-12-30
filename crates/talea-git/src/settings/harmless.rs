//! Impostazioni che un repository può avere senza che serva chiedere nulla all'utente.
//!
//! L'elenco va letto al contrario: ciò che manca viene mostrato, anche se non si sa a che cosa serve. Le
//! versioni nuove di git ne aggiungono sempre, e un elenco di quelle pericolose sarebbe sempre indietro.

#[cfg(test)]
mod tests;

use std::path::Path;

use talea_core::{has_clear_server, local_folder_in};

use super::harmless_names::{CORE, REMOTE, SECTIONS};
use super::{delegates_merges, split};
use crate::fetch::usual_names;
use crate::work_trees::is_on_another_computer;

/// Vero se l'impostazione non avvia nulla, non porta git a lavorare altrove, non cambia ciò che Talea mostra e non
/// decide che cosa fare del lavoro dell'utente: inviarne di più, o togliere dei branch o dei tag. `key` è scritta come
/// la elenca git: sezione e nome in minuscolo.
pub fn is_harmless(key: &str, value: &str) -> bool {
    let (section, subsection, name) = split(key);
    let has_subsection = subsection.is_some();
    // Il valore può comunque portare a un altro computer, e su Windows basta cercarlo per farsi riconoscere.
    let is_elsewhere = is_on_another_computer(Path::new(value), Path::new("."));
    let is_known = match (section, has_subsection) {
        ("core", false) => {
            CORE.contains(&name)
                || (name == "fsmonitor" && ["true", "false"].contains(&value))
                // Senza, i commit di un branch eliminato non li ritrova nessuno.
                || (name == "logallrefupdates" && ["true", "always"].contains(&value))
        }
        // Altri programmi scrivono qui i propri appunti: git non usa nomi con un trattino.
        ("branch" | "remote", true) if name.contains('-') => true,
        ("branch", true) => {
            ["description", "merge", "pushremote", "rebase", "remote"].contains(&name)
        }
        ("branch", false) => ["autosetupmerge", "autosetuprebase", "sort"].contains(&name),
        ("remote", false) => name == "pushdefault",
        // Inviando a una cartella di questo PC partono i suoi hook, e li ha scelti chi l'ha preparata.
        ("remote", true) if ["url", "pushurl"].contains(&name) => {
            return is_ordinary(value) && local_folder_in(value).is_none();
        }
        // Un'altra può far passare i commit di una pull request per quelli di un branch.
        ("remote", true) if name == "fetch" => {
            subsection.is_some_and(|remote| usual_names(remote, value).is_some())
        }
        ("remote", true) => REMOTE.contains(&name),
        ("submodule", false) => ["active", "fetchjobs", "recurse"].contains(&name),
        ("submodule", true) if name == "url" => return is_ordinary(value),
        ("submodule", true) if name == "update" => !value.starts_with('!'),
        ("submodule", true) => [
            "active",
            "branch",
            "fetchrecursesubmodules",
            "ignore",
            "shallow",
        ]
        .contains(&name),
        ("extensions", false) if name == "refstorage" => ["files", "reftable"].contains(&value),
        ("extensions", false) => [
            "compatobjectformat",
            "noop",
            "noop-v1",
            "objectformat",
            "preciousobjects",
            "relativeworktrees",
            "worktreeconfig",
        ]
        .contains(&name),
        ("alias", _) => !super::names_a_program(key, value),
        ("checkout", false) => ["defaultremote", "guess", "workers"].contains(&name),
        ("commit", false) => {
            ["cleanup", "gpgsign", "status", "template", "verbose"].contains(&name)
        }
        ("credential", _) => ["usehttppath", "username"].contains(&name),
        ("diff", false) => !["external", "orderfile"].contains(&name),
        ("diff", true) => [
            "binary",
            "cachetextconv",
            "funcname",
            "wordregex",
            "xfuncname",
        ]
        .contains(&name),
        ("fetch", false) => ["all", "parallel", "prune", "writecommitgraph"].contains(&name),
        ("filter", true) => name == "required",
        // Quanto aspettare prima di eliminare ciò che non è più in nessun branch.
        ("gc", _) => name != "recentobjectshook" && !name.contains("expire"),
        ("gpg", false) => ["format", "mintrustlevel"].contains(&name),
        ("http", _) => ["postbuffer", "version"].contains(&name),
        ("lfs", _) => is_harmless_for_lfs(subsection, name),
        ("merge", false) => true,
        ("merge", true) => ["name", "recursive"].contains(&name),
        ("pull", _) => !delegates_merges(key, value),
        ("push", _) => !["followtags", "pushoption"].contains(&name),
        ("rebase", false) => name != "instructionformat",
        ("receive", false) => name != "procreceiverefs",
        ("tag", false) => ["forcesignannotated", "gpgsign", "sort"].contains(&name),
        _ => SECTIONS.contains(&section),
    };
    is_known && !is_elsewhere
}

/// Git LFS è un programma a sé, con le sue estensioni e i suoi programmi per trasferire i file. E li invia dove dice
/// lui, che può non essere il remoto.
fn is_harmless_for_lfs(subsection: Option<&str>, name: &str) -> bool {
    let subsection = subsection.map(str::to_ascii_lowercase).unwrap_or_default();
    let is_program =
        subsection.starts_with("extension.") || subsection.starts_with("customtransfer.");
    !is_program && !["pushurl", "standalonetransferagent", "url"].contains(&name)
}

/// Vero per gli indirizzi che git raggiunge da sé, e di cui si capisce il server. Per `nome::altro` avvia invece un
/// programma con quel nome, e per `ext::comando` un comando qualsiasi.
fn is_ordinary(url: &str) -> bool {
    let is_reached_by_git = match (url.split_once("://"), url.split_once("::")) {
        (Some((protocol, _)), _) if !protocol.contains(':') => {
            ["file", "git", "http", "https", "ssh"].contains(&protocol)
        }
        (_, Some((protocol, _))) => {
            // In `me@[::1]:cartella` sono parte di un indirizzo.
            !protocol
                .chars()
                .all(|letter| letter.is_ascii_alphanumeric() || "+.-".contains(letter))
        }
        _ => true,
    };
    is_reached_by_git && has_clear_server(url)
}
