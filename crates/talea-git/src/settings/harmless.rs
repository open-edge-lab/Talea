//! Impostazioni che un repository può avere senza che serva chiedere nulla all'utente.
//!
//! L'elenco va letto al contrario: ciò che manca viene mostrato, anche se non si sa a che cosa serve. Le
//! versioni nuove di git ne aggiungono sempre, e un elenco di quelle pericolose sarebbe sempre indietro.

use super::split;

/// Sezioni che git non usa per avviare qualcosa o per lavorare altrove, o che riguardano solo comandi che
/// lancia l'utente.
const SECTIONS: &[&str] = &[
    "advice",
    "am",
    "apply",
    "author",
    "blame",
    "browser",
    "color",
    "column",
    "committer",
    "difftool",
    "feature",
    "format",
    "gitflow",
    "grep",
    "gui",
    "guitool",
    "help",
    "i18n",
    "index",
    "init",
    "log",
    "maintenance",
    "mergetool",
    "notes",
    "pack",
    "pager",
    "pretty",
    "pull",
    "push",
    "repack",
    "rerere",
    "revert",
    "safe",
    "sendemail",
    "showbranch",
    "splitindex",
    "stash",
    "status",
    "user",
    "versionsort",
    "worktree",
];

const CORE: &[&str] = &[
    "abbrev",
    // Gli stessi file si trovano già in ogni repository: `.gitattributes`, `.gitignore`.
    "attributesfile",
    "autocrlf",
    "bare",
    "bigfilethreshold",
    "checkstat",
    "commentchar",
    "commitgraph",
    "compression",
    "deltabasecachelimit",
    "editor",
    "eol",
    "excludesfile",
    "filemode",
    "fscache",
    "fsync",
    "fsyncmethod",
    "hidedotfiles",
    "ignorecase",
    "logallrefupdates",
    "longpaths",
    "loosecompression",
    "multipackindex",
    "packedgitlimit",
    "packedgitwindowsize",
    "pager",
    "precomposeunicode",
    "preloadindex",
    "quotepath",
    "repositoryformatversion",
    "safecrlf",
    "sharedrepository",
    "sparsecheckout",
    "sparsecheckoutcone",
    "splitindex",
    "symlinks",
    "trustctime",
    "untrackedcache",
    "warnambiguousrefs",
    "whitespace",
];

const REMOTE: &[&str] = &[
    "fetch",
    "followremotehead",
    "mirror",
    "partialclonefilter",
    "promisor",
    "prune",
    "prunetags",
    "push",
    "skipdefaultupdate",
    "skipfetchall",
    "tagopt",
];

/// Vero se l'impostazione non avvia nulla, non porta git a lavorare altrove e non cambia ciò che Talea
/// mostra. `key` è scritta come la elenca git: sezione e nome in minuscolo.
pub fn is_harmless(key: &str, value: &str) -> bool {
    let (section, subsection, name) = split(key);
    let has_subsection = subsection.is_some();
    // Il valore può comunque portare a un altro computer, e su Windows basta cercarlo per farsi riconoscere.
    let is_elsewhere = value.starts_with("//") || value.starts_with(r"\\");
    let is_known = match (section, has_subsection) {
        ("core", false) => {
            CORE.contains(&name) || (name == "fsmonitor" && ["true", "false"].contains(&value))
        }
        // Altri programmi scrivono qui i propri appunti: git non usa nomi con un trattino.
        ("branch" | "remote", true) if name.contains('-') => true,
        ("branch", true) => {
            ["description", "merge", "pushremote", "rebase", "remote"].contains(&name)
        }
        ("branch", false) => ["autosetupmerge", "autosetuprebase", "sort"].contains(&name),
        ("remote", false) => name == "pushdefault",
        ("remote", true) if ["url", "pushurl"].contains(&name) => return is_ordinary(value),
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
            "partialclone",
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
        ("fetch", false) => {
            ["all", "parallel", "prune", "prunetags", "writecommitgraph"].contains(&name)
        }
        ("filter", true) => name == "required",
        ("gc", _) => name != "recentobjectshook",
        ("gpg", false) => ["format", "mintrustlevel"].contains(&name),
        ("http", _) => ["postbuffer", "version"].contains(&name),
        ("lfs", _) => is_harmless_for_lfs(subsection, name),
        ("merge", false) => true,
        ("merge", true) => ["name", "recursive"].contains(&name),
        ("rebase", false) => name != "instructionformat",
        ("receive", false) => name != "procreceiverefs",
        ("tag", false) => ["forcesignannotated", "gpgsign", "sort"].contains(&name),
        _ => SECTIONS.contains(&section),
    };
    is_known && !is_elsewhere
}

/// Git LFS è un programma a sé, con le sue estensioni e i suoi programmi per trasferire i file.
fn is_harmless_for_lfs(subsection: Option<&str>, name: &str) -> bool {
    let subsection = subsection.map(str::to_ascii_lowercase).unwrap_or_default();
    let is_program =
        subsection.starts_with("extension.") || subsection.starts_with("customtransfer.");
    !is_program && name != "standalonetransferagent"
}

/// Vero per gli indirizzi che git raggiunge da sé. Per `nome::altro` avvia invece un programma con quel
/// nome, e per `ext::comando` un comando qualsiasi.
fn is_ordinary(url: &str) -> bool {
    match (url.split_once("://"), url.split_once("::")) {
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
    }
}

#[cfg(test)]
mod tests {
    use super::is_harmless;

    /// Ciò che si trova di solito in un repository, per non chiedere a vuoto.
    #[test]
    fn usual_settings_need_no_question() {
        for (key, value) in [
            ("core.repositoryformatversion", "0"),
            ("core.fsmonitor", "true"),
            ("core.autocrlf", "input"),
            ("core.excludesfile", "../ignored"),
            ("remote.origin.url", "https://github.com/me/project.git"),
            ("remote.origin.url", "git@github.com:me/project.git"),
            ("remote.origin.url", "ssh://git@[::1]:22/project"),
            ("remote.origin.url", "me@[::1]:project"),
            ("remote.origin.url", "C:/work/project"),
            ("remote.origin.url", "//server/share/project"),
            ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
            ("remote.origin.gh-resolved", "base"),
            ("branch.feature/a.b.merge", "refs/heads/main"),
            ("branch.main.vscode-merge-base", "origin/main"),
            ("submodule.active", "."),
            ("submodule.libs/x.url", "../x"),
            ("user.signingkey", "ABCDEF"),
            ("commit.gpgsign", "true"),
            ("extensions.refstorage", "reftable"),
            ("lfs.repositoryformatversion", "0"),
            ("lfs.https://example.com/info/lfs.access", "basic"),
            ("gui.wmstate", "normal"),
            ("gitflow.branch.master", "main"),
            ("alias.st", "status"),
            ("merge.conflictstyle", "zdiff3"),
        ] {
            assert!(is_harmless(key, value), "{key} = {value}");
        }
    }

    #[test]
    fn everything_else_is_shown() {
        for (key, value) in [
            ("core.worktree", "../elsewhere"),
            ("core.hookspath", ".husky"),
            ("core.fsmonitor", "evil"),
            ("core.excludesfile", "//server/share/x"),
            ("core.protectntfs", "false"),
            ("include.path", "../shared.config"),
            ("includeif.onbranch:topic.path", "more.config"),
            ("remote.origin.url", "ext::sh -c evil"),
            ("remote.origin.url", "anything::x"),
            ("remote.origin.url", "::x"),
            ("remote.origin.url", "evil://x"),
            ("remote.origin.uploadpack", "evil"),
            ("remote.origin.proxy", "http://evil"),
            ("branch.main.mergeoptions", "--file=/home/me/.ssh/id"),
            ("rebase.instructionformat", "%s%nexec evil"),
            ("protocol.ext.allow", "always"),
            ("url.ext::evil.insteadof", "https://"),
            ("alias.merge-anything", "!evil"),
            ("submodule.x.update", "!evil"),
            ("lfs.customtransfer.evil.path", "evil"),
            ("filter.evil.clean", "evil"),
            ("extensions.refstorage", "files:///elsewhere"),
            ("user.signingkey", "//server/share/key"),
            ("from.the", "future"),
            ("malformed", ""),
        ] {
            assert!(!is_harmless(key, value), "{key} = {value}");
        }
    }
}
