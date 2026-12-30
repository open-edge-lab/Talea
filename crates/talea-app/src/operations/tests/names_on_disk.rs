//! Branch di un remoto che qui si confondono, o che non si possono ricordare. Chi può creare un branch non deve poter
//! far passare i suoi commit per quelli di un altro, né impedire agli altri di ricevere.

mod acting;
mod asked_by_name;
mod attacks;
mod crowds;
mod first_contact;
mod gone;
mod interrupted;
mod other_programs;
mod renamed;
mod rewritten;
mod rules;
mod tags;
mod taken_places;
mod traces;
mod unwritable;

use std::collections::BTreeMap;

use serde_json::{Value, json};
use talea_testkit::TestRepository;

use super::bench::Bench;
use super::team::Team;

/// L'utente ha `main`, e tutto il resto lo riceve con Talea. Nel server ci sono già i commit di tutti.
struct Scene {
    team: Team,
    /// Un commit rivisto, e quello dopo.
    reviewed: String,
    newer: String,
    /// Il commit di uno sconosciuto.
    strange: String,
}

impl Scene {
    async fn new() -> Self {
        let team = Team::sharing(TestRepository::with_commit()).await;
        let commit = |name: &str| {
            team.colleague.write(name, name);
            team.colleague.commit(name);
            let commit = team.colleague.git(&["rev-parse", "HEAD"]);
            let place = format!("HEAD:refs/heads/objects-{}", &commit[..7]);
            team.colleague.git(&["push", "--quiet", "origin", &place]);
            commit
        };
        let (reviewed, newer) = (commit("reviewed.txt"), commit("newer.txt"));
        team.colleague
            .git(&["switch", "--quiet", "--detach", &reviewed]);
        let strange = commit("strange.txt");
        let scene = Self {
            team,
            reviewed,
            newer,
            strange,
        };
        // Restano solo gli oggetti.
        for commit in [&scene.reviewed, &scene.newer, &scene.strange] {
            scene.remove(&format!("objects-{}", &commit[..7]));
        }
        scene
    }

    fn bench(&self) -> &Bench {
        &self.team.bench
    }

    fn set(&self, branch: &str, commit: &str) {
        self.team.server.add_packed("team.git", branch, commit);
    }

    fn set_tag(&self, name: &str, commit: &str) {
        self.set_raw(format!("refs/tags/{name}").as_bytes(), commit);
    }

    /// `name` è completo, e può non essere testo.
    fn set_raw(&self, name: &[u8], commit: &str) {
        let server = &self.team.server;
        server.set_packed("team.git", name, Some(commit));
    }

    fn git(&self, arguments: &[&str]) -> String {
        self.bench().test.git(arguments)
    }

    fn remove(&self, branch: &str) {
        let name = format!("refs/heads/{branch}");
        let server = &self.team.server;
        server.set_packed("team.git", name.as_bytes(), None);
    }

    async fn fetch(&self) {
        self.team.fetch().await;
    }

    /// I branch del remoto come li vede l'utente, tranne `main`.
    async fn shown(&self) -> BTreeMap<String, String> {
        let known = self.bench().call("refs.list", json!({})).await;
        let branches = known["remoteBranches"].as_array().unwrap().iter();
        let text = |value: &Value| value.as_str().unwrap().to_owned();
        let named = branches.map(|branch| (text(&branch["name"]), text(&branch["commit"])));
        named.filter(|(name, _)| name != "main").collect()
    }
}

fn names<const N: usize>(branches: [(&str, &str); N]) -> BTreeMap<String, String> {
    let branches = branches.into_iter();
    let owned = branches.map(|(name, commit)| (name.to_owned(), commit.to_owned()));
    owned.collect()
}

/// Nel remoto `topic` non c'è più, ed è nato `topic/part`. Se dei commit si trovavano solo lì restano con un altro
/// nome: che ci porti un branch qualunque del remoto non basta, perché domani può portare altrove.
#[tokio::test]
async fn the_last_trace_of_some_commits_stays() {
    for is_last in [true, false] {
        let scene = Scene::new().await;
        let topic = if is_last {
            &scene.newer
        } else {
            &scene.reviewed
        };
        scene.set("main", &scene.reviewed);
        scene.set("other", topic);
        scene.set("topic", topic);
        scene.fetch().await;
        scene.remove("topic");
        scene.set("topic/part", &scene.reviewed);
        let trace = format!("topic-{}", &topic[..7]);
        for _ in 0..2 {
            scene.fetch().await;
            let mut expected = names([("other", topic), ("topic/part", &scene.reviewed)]);
            if is_last {
                expected.insert(trace.clone(), topic.clone());
            }
            assert_eq!(scene.shown().await, expected);
        }
    }
}
