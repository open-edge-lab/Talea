//! Quanto basta di HTTP per parlare con `git`: una richiesta per connessione.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

use flate2::read::GzDecoder;

#[derive(Debug)]
pub struct Request {
    method: String,
    pub path: String,
    /// I nomi in minuscolo.
    headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// Niente se la connessione si chiude prima della fine.
    pub fn read(stream: &mut TcpStream) -> Option<Self> {
        let mut reader = BufReader::new(stream.try_clone().ok()?);
        let first = read_line(&mut reader)?;
        let mut parts = first.split(' ');
        let (method, path) = (parts.next()?.to_owned(), parts.next()?.to_owned());
        let mut headers = Vec::new();
        loop {
            let line = read_line(&mut reader)?;
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(':')?;
            headers.push((name.to_lowercase(), value.trim().to_owned()));
        }
        let mut request = Self {
            method,
            path,
            headers,
            body: Vec::new(),
        };
        if request.header("expect").is_some() {
            stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n").ok()?;
        }
        let body = if request.header("transfer-encoding") == Some("chunked") {
            read_chunks(&mut reader)?
        } else {
            let length = request.header("content-length");
            let mut body = vec![0; length.map_or(Some(0), |length| length.parse().ok())?];
            reader.read_exact(&mut body).ok()?;
            body
        };
        request.body = if request.header("content-encoding") == Some("gzip") {
            let mut plain = Vec::new();
            GzDecoder::new(body.as_slice())
                .read_to_end(&mut plain)
                .ok()?;
            plain
        } else {
            body
        };
        Some(request)
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        let mut headers = self.headers.iter();
        let found = headers.find(|(known, _)| known == name)?;
        Some(&found.1)
    }

    pub fn account(&self) -> Option<&String> {
        let mut headers = self.headers.iter();
        headers
            .find(|(name, _)| name == "authorization")
            .map(|(_, account)| account)
    }

    pub fn line(&self) -> String {
        format!("{} {}", self.method, self.path)
    }
}

fn read_line(reader: &mut impl BufRead) -> Option<String> {
    let mut line = String::new();
    let read = reader.read_line(&mut line).ok()?;
    (read > 0).then(|| line.trim_end().to_owned())
}

/// Corpo di cui all'inizio non si sa la lunghezza: ogni pezzo la dichiara, e l'ultimo è vuoto.
fn read_chunks(reader: &mut impl BufRead) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let length = usize::from_str_radix(&read_line(reader)?, 16).ok()?;
        let mut part = vec![0; length];
        reader.read_exact(&mut part).ok()?;
        read_line(reader)?;
        if length == 0 {
            return Some(body);
        }
        body.extend(part);
    }
}

/// Comincia una risposta. `headers` sono righe complete.
pub fn start(stream: &mut TcpStream, code: u16, headers: &str, length: usize) {
    let head = format!(
        "HTTP/1.1 {code} Answer\r\n{headers}Content-Length: {length}\r\nConnection: close\r\n\r\n"
    );
    // Se chi ha chiesto se n'è andato, non c'è nessuno a cui dirlo.
    let _ = stream.write_all(head.as_bytes());
}

pub fn answer(stream: &mut TcpStream, code: u16, headers: &str, content: &[u8]) {
    start(stream, code, headers, content.len());
    let _ = stream.write_all(content);
}

/// Intestazione con cui ci si fa riconoscere: nome e password in base 64.
pub fn basic_account(user: &str, password: &str) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let account = format!("{user}:{password}");
    let groups = account.as_bytes().chunks(3).map(|group| {
        let bits = (0..3).fold(0, |bits, index| {
            bits << 8 | usize::from(group.get(index).copied().unwrap_or(0))
        });
        let letters = [18, 12, 6, 0].map(|shift| char::from(LETTERS[bits >> shift & 63]));
        let kept = group.len() + 1;
        let mut text: String = letters[..kept].iter().collect();
        text.push_str(&"=".repeat(4 - kept));
        text
    });
    format!("Basic {}", groups.collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::basic_account;

    #[test]
    fn accounts_are_written_as_in_the_standard() {
        assert_eq!(
            basic_account("Aladdin", "open sesame"),
            "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ=="
        );
    }
}
