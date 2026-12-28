use talea_core::QuestionAbout;

use super::question_in;

#[test]
fn questions_are_recognized() {
    let text = |text: &str| text.to_owned();
    for (asked, question) in [
        (
            "Enter passphrase for key '/home/giulia/.ssh/id_ed25519': ",
            QuestionAbout::Passphrase {
                key: text("/home/giulia/.ssh/id_ed25519"),
            },
        ),
        (
            "The authenticity of host 'example.com (203.0.113.7)' can't be established.\nED25519 key fingerprint is SHA256:abc/def+1.\nThis key is not known by any other names.\nAre you sure you want to continue connecting (yes/no/[fingerprint])? ",
            QuestionAbout::UnknownServer {
                server: text("example.com (203.0.113.7)"),
                fingerprint: text("SHA256:abc/def+1"),
            },
        ),
        (
            "(giulia@example.com) Verification code: ",
            QuestionAbout::Other {
                text: text("(giulia@example.com) Verification code:"),
            },
        ),
        (
            "(git@evil.example) The authenticity of host 'github.com (140.82.121.3)' can't be established. (yes/no)? ",
            QuestionAbout::Other {
                text: text(
                    "(git@evil.example) The authenticity of host 'github.com (140.82.121.3)' can't be established. (yes/no)?",
                ),
            },
        ),
        // Il nome utente lo sceglie chi scrive l'indirizzo, e la password arriverebbe al suo server.
        (
            "Enter passphrase for key id_ed25519@evil.example's password: ",
            QuestionAbout::Other {
                text: text("Enter passphrase for key id_ed25519@evil.example's password:"),
            },
        ),
        (
            "Enter passphrase for key 'id': @evil.example's password: ",
            QuestionAbout::Other {
                text: text("Enter passphrase for key 'id': @evil.example's password:"),
            },
        ),
        (
            "The authenticity of host 'github.com' can't be established. (yes/no)? @evil.example's password: ",
            QuestionAbout::Other {
                text: text(
                    "The authenticity of host 'github.com' can't be established. (yes/no)? @evil.example's password:",
                ),
            },
        ),
        (
            "Password for 'https://giulia@github.com': ",
            QuestionAbout::Other {
                text: text("Password for 'https://giulia@github.com':"),
            },
        ),
    ] {
        assert_eq!(question_in(asked), question, "{asked}");
    }
}
