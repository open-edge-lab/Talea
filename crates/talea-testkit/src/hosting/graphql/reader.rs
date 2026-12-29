//! Legge una domanda parola per parola.

use super::Selected;

pub struct Reader {
    words: std::vec::IntoIter<String>,
}

impl Reader {
    pub fn new(text: &str) -> Self {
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

    pub fn next(&mut self) -> Option<String> {
        self.words.next()
    }

    pub fn peek(&self) -> &str {
        self.words
            .as_slice()
            .first()
            .map_or("", |word| word.as_str())
    }

    pub fn expect(&mut self, wanted: &str) {
        assert_eq!(self.next().as_deref(), Some(wanted));
    }

    pub fn skip_parentheses(&mut self) {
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

    pub fn fields(&mut self) -> Vec<Selected> {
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
