//! Le persone iscritte a un servizio finto.

/// Una persona. La sua immagine sta nel servizio stesso.
#[derive(Debug, Clone)]
pub struct TestPerson {
    pub login: String,
    pub name: Option<String>,
    /// Indirizzo dell'immagine, se ne ha una.
    pub picture: Option<String>,
}

#[derive(Debug, Default)]
pub struct People(Vec<TestPerson>);

impl People {
    pub fn add(&mut self, person: TestPerson) {
        self.0.retain(|known| known.login != person.login);
        self.0.push(person);
    }

    pub fn of(&self, login: &str) -> Option<&TestPerson> {
        self.0.iter().find(|person| person.login == login)
    }
}

impl super::HostingServer {
    /// Iscrive una persona, senza immagine.
    pub fn add_person(&self, login: &str, name: &str) {
        self.site().people.add(TestPerson {
            login: login.to_owned(),
            name: Some(name.to_owned()).filter(|name| !name.is_empty()),
            picture: None,
        });
    }
}
