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
pub struct People {
    known: Vec<TestPerson>,
    /// Chi può leggere, ma non cambiare nulla.
    readers: Vec<String>,
}

impl People {
    pub fn add(&mut self, person: TestPerson) {
        self.known.retain(|known| known.login != person.login);
        self.known.push(person);
    }

    pub fn of(&self, login: &str) -> Option<&TestPerson> {
        self.known.iter().find(|person| person.login == login)
    }

    /// Chi ha confermato un indirizzo di posta: qui ognuno ha il suo login su `example.com`.
    pub fn with_email(&self, email: &str) -> Option<&TestPerson> {
        self.of(email.strip_suffix("@example.com")?)
    }

    pub fn all(&self) -> impl Iterator<Item = &TestPerson> {
        self.known.iter()
    }

    pub fn can_write(&self, login: &str) -> bool {
        !self.readers.iter().any(|reader| reader == login)
    }
}

impl super::HostingServer {
    /// Da qui in poi una persona può solo leggere.
    pub fn let_only_read(&self, login: &str) {
        self.site().people.readers.push(login.to_owned());
    }

    /// Dà un'immagine a una persona. Chiunque la può scaricare, e nessuno deve farsi riconoscere.
    pub fn add_picture(&self, login: &str) {
        let address = format!("{}/pictures/{login}.png?v=1", self.address());
        let mut site = self.site();
        let mut known = site.people.known.iter_mut();
        let person = known.find(|person| person.login == login);
        person.expect("a person").picture = Some(address);
    }

    /// Iscrive una persona, senza immagine.
    pub fn add_person(&self, login: &str, name: &str) {
        self.site().people.add(TestPerson {
            login: login.to_owned(),
            name: Some(name.to_owned()).filter(|name| !name.is_empty()),
            picture: None,
        });
    }
}
