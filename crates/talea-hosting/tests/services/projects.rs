//! L'elenco dei progetti.

use talea_core::{ProjectPage, SecretText};
use talea_hosting::{ListProjects, ServiceCall};

use crate::Bench;

impl Bench {
    async fn projects(&self, token: &SecretText, after: Option<&str>) -> ProjectPage {
        let after = after.map(str::to_owned);
        let listing = ListProjects { after };
        listing.make(self.talk(token)).await.unwrap()
    }
}

#[tokio::test]
async fn the_projects_arrive_a_page_at_a_time() {
    for bench in Bench::both() {
        for name in ["app", "site", "firmware", "orders"] {
            bench
                .server
                .add_project(&format!("team/{name}"), name == "orders");
        }
        let token = SecretText::new(bench.server.give_personal_token("giulia"));
        let first = bench.projects(&token, None).await;
        let names = |page: &ProjectPage| {
            let names = page.projects.iter().map(|it| it.path.to_string());
            names.collect::<Vec<_>>()
        };
        assert_eq!(names(&first), ["team/app", "team/site", "team/firmware"]);
        let next = first.next.as_deref().unwrap();
        let last = bench.projects(&token, Some(next)).await;
        assert_eq!(
            (names(&last), &last.next),
            (vec!["team/orders".to_owned()], &None)
        );

        let [orders] = last.projects.as_slice() else {
            panic!("one project");
        };
        assert!(orders.is_private && !first.projects[0].is_private);
        assert_eq!(orders.description, "Only for us");
        assert_eq!(orders.changed_at, Some(1_798_545_449));
        let address = format!("{}/team/orders.git", bench.server.address());
        assert_eq!(orders.address, address);
        assert_eq!(first.projects[0].description, "");
    }
}

/// Un nome che i servizi non ammettono non diventa un indirizzo da clonare.
#[tokio::test]
async fn an_impossible_name_is_left_out() {
    for bench in Bench::both() {
        bench.server.add_project_named_by_hand("team/../../evil");
        bench
            .server
            .add_project_named_by_hand("team/app --upload-pack=x");
        bench.server.add_project_named_by_hand("team/app");
        let token = SecretText::new(bench.server.give_personal_token("giulia"));
        let page = bench.projects(&token, None).await;
        assert_eq!(page.projects.len(), 1);
        assert_eq!(page.projects[0].path.as_str(), "team/app");
    }
}
