//! Quanto basta di GraphQL: sceglie da un dato completo solo ciò che una domanda chiede.

use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::http::Request;

/// Una domanda, con i suoi valori.
#[derive(Debug)]
pub struct Asked {
    pub name: String,
    variables: Value,
    fields: Vec<Selected>,
}

#[derive(Debug, Clone)]
enum Selected {
    Field {
        /// Come chiamarlo nella risposta.
        alias: String,
        name: String,
        fields: Vec<Selected>,
    },
    /// Solo per i dati di un certo tipo.
    Only {
        kind: String,
        fields: Vec<Selected>,
    },
    Spread(String),
}

pub fn name_of(request: &Request) -> Option<String> {
    Some(Asked::by(request)?.name)
}

impl Asked {
    /// Niente se non è una domanda in GraphQL.
    pub fn by(request: &Request) -> Option<Self> {
        if !request.path.ends_with("/graphql") {
            return None;
        }
        let content: Value = serde_json::from_slice(&request.body).ok()?;
        let mut reader = Reader::new(content["query"].as_str()?);
        let mut pieces = HashMap::new();
        let mut asked = None;
        while let Some(word) = reader.next() {
            match word.as_str() {
                "query" | "mutation" => {
                    let name = reader.next().expect("name of the question");
                    reader.skip_parentheses();
                    asked = Some((name, reader.fields()));
                }
                "fragment" => {
                    let name = reader.next().expect("name of the fragment");
                    reader.expect("on");
                    reader.next();
                    pieces.insert(name, reader.fields());
                }
                other => panic!("{other:?} does not start a question"),
            }
        }
        let (name, fields) = asked?;
        Some(Self {
            name,
            variables: content["variables"].clone(),
            fields: spread(fields, &pieces),
        })
    }

    /// Numero che accompagna la domanda. GitLab lo vuole scritto come testo.
    pub fn number(&self, name: &str) -> Option<u32> {
        let value = &self.variables[name];
        let written = value.as_str().and_then(|text| text.parse().ok());
        written.or_else(|| u32::try_from(value.as_u64()?).ok())
    }

    /// Valori che accompagnano la domanda, con un nome che comincia così.
    pub fn texts_named(&self, start: &str) -> Vec<(String, String)> {
        let values = self.variables.as_object().into_iter().flatten();
        let named = values.filter(|(name, _)| {
            let number = name.strip_prefix(start);
            number.is_some_and(|number| number.parse::<u32>().is_ok())
        });
        let texts =
            named.filter_map(|(name, value)| Some((name.clone(), value.as_str()?.to_owned())));
        texts.collect()
    }

    /// Elenco di testi che accompagna la domanda.
    pub fn texts(&self, name: &str) -> Vec<String> {
        let values = self.variables[name].as_array().into_iter().flatten();
        let texts = values.filter_map(Value::as_str);
        texts.map(str::to_owned).collect()
    }

    /// Valore che accompagna la domanda, se è un testo.
    pub fn text(&self, name: &str) -> Option<&str> {
        self.variables[name].as_str()
    }

    /// Ciò che è stato chiesto. Un campo che nei dati non c'è è un errore della domanda.
    pub fn select(&self, data: &Value) -> Result<Value, String> {
        select(&self.fields, data, &self.name)
    }
}

fn spread(fields: Vec<Selected>, pieces: &HashMap<String, Vec<Selected>>) -> Vec<Selected> {
    let fields = fields.into_iter().flat_map(|field| match field {
        Selected::Spread(name) => {
            let piece = pieces.get(&name).expect("a known fragment").clone();
            spread(piece, pieces)
        }
        Selected::Field {
            alias,
            name,
            fields,
        } => vec![Selected::Field {
            alias,
            name,
            fields: spread(fields, pieces),
        }],
        Selected::Only { kind, fields } => vec![Selected::Only {
            kind,
            fields: spread(fields, pieces),
        }],
    });
    fields.collect()
}

fn select(fields: &[Selected], data: &Value, place: &str) -> Result<Value, String> {
    let known = match data {
        Value::Object(known) => known,
        Value::Array(items) => {
            let items = items.iter().map(|item| select(fields, item, place));
            return Ok(Value::Array(items.collect::<Result<_, _>>()?));
        }
        // Un dato che manca non ha campi.
        other if fields.is_empty() || other.is_null() => return Ok(other.clone()),
        other => return Err(format!("{place} has no fields: it is {other}")),
    };
    if fields.is_empty() {
        return Err(format!("{place} needs its fields"));
    }
    let mut chosen = Map::new();
    for field in fields {
        match field {
            Selected::Only { kind, fields } => {
                let Some(actual) = known.get("__typename") else {
                    return Err(format!("the test data of {place} do not say their type"));
                };
                if actual == kind {
                    let mut all = Value::Object(std::mem::take(&mut chosen));
                    blend(&mut all, select(fields, data, place)?);
                    let Value::Object(all) = all else {
                        unreachable!("an object stays an object");
                    };
                    chosen = all;
                }
            }
            Selected::Field {
                alias,
                name,
                fields,
            } => {
                let place = format!("{place}.{name}");
                // Lo stesso campo chiesto più volte, con valori diversi, si distingue dal nome che gli si dà.
                let value = known.get(alias).or_else(|| known.get(name));
                let value = value.ok_or_else(|| format!("there is no field {place}"))?;
                let value = select(fields, value, &place)?;
                match chosen.get_mut(alias) {
                    Some(known) => blend(known, value),
                    None => drop(chosen.insert(alias.clone(), value)),
                }
            }
            Selected::Spread(_) => unreachable!("already replaced"),
        }
    }
    Ok(Value::Object(chosen))
}

/// Lo stesso campo può essere chiesto da due parti della domanda, con sotto cose diverse.
fn blend(known: &mut Value, more: Value) {
    match (known, more) {
        (Value::Object(known), Value::Object(more)) => {
            for (name, value) in more {
                match known.get_mut(&name) {
                    Some(known) => blend(known, value),
                    None => drop(known.insert(name, value)),
                }
            }
        }
        (Value::Array(known), Value::Array(more)) => {
            for (known, value) in known.iter_mut().zip(more) {
                blend(known, value);
            }
        }
        (known, more) => *known = more,
    }
}

/// Legge una domanda parola per parola.
struct Reader {
    words: std::vec::IntoIter<String>,
}

impl Reader {
    fn new(text: &str) -> Self {
        let mut words: Vec<String> = Vec::new();
        let mut is_new = true;
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or_default();
            for letter in line.chars() {
                if letter.is_alphanumeric() || letter == '_' {
                    if is_new {
                        words.push(String::new());
                    }
                    words.last_mut().expect("a word").push(letter);
                    is_new = false;
                } else {
                    is_new = true;
                    if !letter.is_whitespace() && letter != ',' {
                        words.push(letter.to_string());
                    }
                }
            }
            is_new = true;
        }
        Self {
            words: words.into_iter(),
        }
    }

    fn next(&mut self) -> Option<String> {
        self.words.next()
    }

    fn peek(&self) -> &str {
        self.words
            .as_slice()
            .first()
            .map_or("", |word| word.as_str())
    }

    fn expect(&mut self, wanted: &str) {
        assert_eq!(self.next().as_deref(), Some(wanted));
    }

    fn skip_parentheses(&mut self) {
        if self.peek() != "(" {
            return;
        }
        let mut depth = 0;
        while let Some(word) = self.next() {
            match word.as_str() {
                "(" => depth += 1,
                ")" => depth -= 1,
                _ => {}
            }
            if depth == 0 {
                return;
            }
        }
    }

    fn fields(&mut self) -> Vec<Selected> {
        if self.peek() != "{" {
            return Vec::new();
        }
        self.expect("{");
        let mut fields = Vec::new();
        loop {
            let word = self.next().expect("the end of the question");
            match word.as_str() {
                "}" => return fields,
                "." => {
                    self.expect(".");
                    self.expect(".");
                    let word = self.next().expect("a type or a fragment");
                    fields.push(if word == "on" {
                        let kind = self.next().expect("a type");
                        let fields = self.fields();
                        Selected::Only { kind, fields }
                    } else {
                        Selected::Spread(word)
                    });
                }
                _ => {
                    let name = if self.peek() == ":" {
                        self.next();
                        self.next().expect("the name after the alias")
                    } else {
                        word.clone()
                    };
                    self.skip_parentheses();
                    fields.push(Selected::Field {
                        alias: word,
                        name,
                        fields: self.fields(),
                    });
                }
            }
        }
    }
}
