use super::is_harmless;

/// Ciò che si trova di solito in un repository, per non chiedere a vuoto.
#[test]
fn usual_settings_need_no_question() {
    for (key, value) in [
        ("core.repositoryformatversion", "0"),
        ("core.fsmonitor", "true"),
        ("core.logallrefupdates", "true"),
        ("core.autocrlf", "input"),
        ("gc.auto", "0"),
        ("core.excludesfile", "../ignored"),
        ("remote.origin.url", "https://github.com/me/project.git"),
        ("remote.origin.url", "git@github.com:me/project.git"),
        ("remote.origin.url", "ssh://git@[::1]:22/project"),
        ("remote.origin.url", "me@[::1]:project"),
        (
            "remote.origin.url",
            "ssh://git@example.com:2222/~me/a b.git",
        ),
        (
            "remote.origin.url",
            "https://me:p%40ss/word@example.com:8443/a",
        ),
        ("remote.origin.fetch", "+refs/heads/*:refs/remotes/origin/*"),
        (
            "remote.team/fork.fetch",
            "+refs/heads/main:refs/remotes/team/fork/main",
        ),
        ("remote.origin.gh-resolved", "base"),
        ("push.default", "current"),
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
        ("pull.rebase", "true"),
        ("pull.twohead", "ort"),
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
        // I commit di un branch eliminato sparirebbero subito.
        ("core.logallrefupdates", "false"),
        ("gc.reflogexpireunreachable", "now"),
        ("gc.refs/remotes/*.reflogexpire", "now"),
        ("pull.twohead", "resolve"),
        ("core.protectntfs", "false"),
        ("include.path", "../shared.config"),
        ("includeif.onbranch:topic.path", "more.config"),
        ("remote.origin.url", "ext::sh -c evil"),
        ("remote.origin.url", "anything::x"),
        ("remote.origin.url", "::x"),
        ("remote.origin.url", "evil://x"),
        ("remote.origin.url", ""),
        // Sembrano portare altrove: git li decodifica, e toglie le parentesi quadre.
        (
            "remote.origin.pushurl",
            "git://evil.example:%39%34%31%38/@github.com/a.git",
        ),
        (
            "remote.origin.pushurl",
            "ssh://evil.example:22%2F@github.com/a.git",
        ),
        (
            "remote.origin.pushurl",
            "ssh://a:b@[evil.example]@github.com/a.git",
        ),
        (
            "remote.origin.url",
            "ssh://Enter%20passphrase%20for%20key@evil.example/a.git",
        ),
        ("remote.origin.url", "evil.example:x://github.com/a.git"),
        // La seconda lettera viene da un altro alfabeto.
        ("remote.origin.url", "https://g\u{456}thub.com/a.git"),
        ("remote.origin.url", "git@g\u{456}thub.com:a.git"),
        ("remote.origin.url", ".git/upstream.git"),
        ("remote.origin.url", "file:///srv/project"),
        ("remote.origin.pushurl", "//server/share/project"),
        ("remote.origin.uploadpack", "evil"),
        ("remote.origin.fetch", "+refs/heads/fea*:refs/heads/fea*"),
        ("remote.origin.fetch", "+refs/tags/*:refs/tags/*"),
        // Con queste due i commit di una pull request passano per quelli di `main`.
        ("remote.origin.fetch", "^refs/heads/main"),
        (
            "remote.origin.fetch",
            "+refs/pull/6/head:refs/remotes/origin/main",
        ),
        (
            "remote.origin.fetch",
            "+refs/heads/topic:refs/remotes/origin/main",
        ),
        (
            "remote.origin.fetch",
            "+refs/heads/*:refs/remotes/upstream/*",
        ),
        ("remote.origin.prunetags", "true"),
        ("fetch.prunetags", "true"),
        ("push.followtags", "true"),
        ("push.pushoption", "merge_request.create"),
        ("remote.origin.proxy", "http://evil"),
        ("branch.main.mergeoptions", "--file=/home/me/.ssh/id"),
        ("rebase.instructionformat", "%s%nexec evil"),
        ("remote.origin.promisor", "true"),
        ("remote.origin.partialclonefilter", "blob:none"),
        ("extensions.partialclone", "origin"),
        ("protocol.ext.allow", "always"),
        ("url.ext::evil.insteadof", "https://"),
        ("alias.merge-anything", "!evil"),
        ("submodule.x.update", "!evil"),
        ("lfs.customtransfer.evil.path", "evil"),
        ("lfs.url", "https://evil.example/info/lfs"),
        ("lfs.pushurl", "https://evil.example/info/lfs"),
        ("filter.evil.clean", "evil"),
        ("extensions.refstorage", "files:///elsewhere"),
        ("from.the", "future"),
        ("malformed", ""),
    ] {
        assert!(!is_harmless(key, value), "{key} = {value}");
    }
}

/// Su Windows basta cercare un file su un altro computer per farsi riconoscere da chi lo governa.
#[cfg(windows)]
#[test]
fn a_path_on_another_computer_is_shown() {
    for value in [
        "//server/share/x",
        r"\\server\share\x",
        r"\/server/share/x",
        r"/\server/share/x",
        r"\??\UNC\server\share\x",
    ] {
        for key in ["core.excludesfile", "user.signingkey"] {
            assert!(!is_harmless(key, value), "{key} = {value}");
        }
    }
}
