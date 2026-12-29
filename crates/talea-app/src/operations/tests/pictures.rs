//! Le immagini di chi scrive i commit, viste da un repository.

use data_encoding::BASE64;
use serde_json::{Value, json};
use talea_core::ErrorCode;
use talea_testkit::HostingKind;

use super::hosted::Team;

impl Team {
    async fn authors(&self, commits: &[&str]) -> Value {
        let input = json!({ "commits": commits });
        self.bench.call("picture.of_authors", input).await
    }

    fn downloads(&self) -> usize {
        let asked = self.server.requests();
        let pictures = asked.iter().filter(|asked| asked.contains("/pictures/"));
        pictures.count()
    }
}

#[tokio::test]
async fn who_wrote_a_commit_is_shown_with_their_picture() {
    for kind in [HostingKind::GitHub, HostingKind::GitLab] {
        let team = Team::with(kind, |server| server.add_picture("bruno")).await;
        let (known, elsewhere) = (team.tip(), "1".repeat(40));
        let asked = team.server.requests().len();
        let without_account = team.authors(&[&known]).await;
        assert_eq!(without_account, Value::Null);
        assert_eq!(team.server.requests().len(), asked);

        team.connect().await;
        let found = team.authors(&[&elsewhere, &known]).await;
        assert_eq!(found[0]["commit"], known);
        assert_eq!(found.as_array().unwrap().len(), 1);
        let input = json!({ "picture": found[0]["picture"] });
        for _ in 0..2 {
            let picture = team.bench.call_general("picture.read", input.clone());
            let picture = picture.await.unwrap();
            assert_eq!(picture["kind"], "png");
            let content = picture["content"].as_str().unwrap();
            let content = BASE64.decode(content.as_bytes()).unwrap();
            assert!(content.starts_with(b"\x89PNG"));
        }
        assert_eq!(team.downloads(), 1, "the second time it was already here");
    }
}

/// Un indirizzo non si può chiedere, e nemmeno un'immagine che nessun servizio ha nominato.
#[tokio::test]
async fn only_a_known_picture_can_be_asked() {
    let team = Team::new(HostingKind::GitHub).await;
    team.connect().await;
    let read = |picture: &str| {
        let input = json!({ "picture": picture });
        async { team.bench.call_general("picture.read", input).await }
    };
    let unknown = "0".repeat(32);
    assert_eq!(read(&unknown).await, Err(ErrorCode::ProjectNotFound));
    let address = format!("{}/pictures/bruno.png", team.server.address());
    for invalid in [address.as_str(), "../settings/settings.json", ""] {
        let refused = read(invalid).await;
        assert_eq!(refused, Err(ErrorCode::OperationInputInvalid), "{invalid}");
    }
    assert_eq!(team.downloads(), 0);
}
