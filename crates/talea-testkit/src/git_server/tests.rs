use super::{GitServer, Mischief};
use crate::TestRepository;

fn colleague(url: &str) -> TestRepository {
    let test = TestRepository::unborn();
    test.git(&["remote", "add", "origin", url]);
    test.git(&["pull", "--quiet", "origin", "main"]);
    test
}

#[test]
fn two_people_can_work_on_it() {
    let server = GitServer::start();
    let url = server.create("team.git");
    let test = TestRepository::with_commit();
    // Oltre un certo peso git comprime le richieste, o le invia a pezzi.
    test.write("large.txt", &"many words, and more\n".repeat(200_000));
    test.commit("Large");
    let options = ["-c", "http.postBuffer=65536"];
    test.git(&[&options[..], &["push", "--quiet", &url, "main"]].concat());

    let other = colleague(&url);
    assert_eq!(other.read("large.txt"), test.read("large.txt"));
    assert_eq!(
        server.git("team.git", &["rev-list", "--count", "main"]),
        "2"
    );
    let requests = server.requests();
    assert_eq!(
        requests[0],
        "GET /team.git/info/refs?service=git-receive-pack"
    );
}

#[test]
fn it_misbehaves_only_when_asked() {
    let server = GitServer::start();
    let url = server.create("team.git");
    let test = TestRepository::with_commit();
    test.git(&["push", "--quiet", &url, "main"]);
    for mischief in [
        Mischief::Refuses(403),
        Mischief::FallsAfter(20),
        Mischief::FallsBeforeAnswering,
        Mischief::SendsAPage,
    ] {
        server.misbehave(mischief);
        test.git_expecting_failure(&["clone", "--quiet", &url, "../copy"]);
        server.misbehave(Mischief::None);
        test.git(&["clone", "--quiet", &url, "../copy"]);
        std::fs::remove_dir_all(test.parent().join("copy")).unwrap();
    }
    server.require_account("me", "secret");
    test.git_expecting_failure(&["-c", "credential.helper=", "ls-remote", &url]);
    let known = url.replace("http://", "http://me:secret@");
    test.git(&["ls-remote", &known]);
}
