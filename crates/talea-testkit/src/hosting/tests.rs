use serde_json::json;

use super::graphql::Asked;
use crate::http::Request;

fn asked(query: &str) -> Asked {
    let body = json!({ "query": query, "variables": {} });
    Asked::by(&Request::about("/api/graphql", body.to_string())).unwrap()
}

#[test]
fn only_what_is_asked_is_answered() {
    let asked = asked(
        "query Projects($name: String!) {
            # Un commento.
            project(name: $name, first: 10) { title: name, people { ...Known } }
        }
        fragment Known on User { login ... on Bot { owner } }",
    );
    assert_eq!(asked.name, "Projects");
    let person = json!({ "__typename": "User", "login": "giulia", "name": "Giulia" });
    let robot = json!({ "__typename": "Bot", "login": "robot", "owner": "team" });
    let data = json!({ "project": { "name": "app", "secret": 1, "people": [person, robot] } });
    let expected = json!({ "project": {
        "title": "app",
        "people": [{ "login": "giulia" }, { "login": "robot", "owner": "team" }],
    } });
    assert_eq!(asked.select(&data), Ok(expected));
}

#[test]
fn a_wrong_question_is_an_error() {
    let data = json!({ "project": { "name": "app", "owner": null } });
    let missing = asked("query Q { project { nome } }").select(&data);
    assert_eq!(missing, Err("there is no field Q.project.nome".to_owned()));
    let incomplete = asked("query Q { project }").select(&data);
    assert_eq!(incomplete, Err("Q.project needs its fields".to_owned()));
    let deeper = asked("query Q { project { name { first } } }").select(&data);
    assert!(deeper.is_err());
    // Chi non c'è non ha campi, ma si può chiedere.
    let nobody = asked("query Q { project { owner { login } } }").select(&data);
    assert_eq!(nobody, Ok(json!({ "project": { "owner": null } })));
}
