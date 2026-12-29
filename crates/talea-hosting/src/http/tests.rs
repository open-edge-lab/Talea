use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

use hyper::{Method, Uri};
use hyper_util::client::proxy::matcher::Matcher;
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};
use tower_service::Service;

use super::connector::Connector;
use super::{HttpClient, Question, encoded};
use crate::error::HostingError;

/// Serve una connessione sola, e dice che cosa ne è stato.
fn listen<T: Send + 'static>(
    serve: impl FnOnce(TcpStream) -> T + Send + 'static,
) -> (u16, JoinHandle<T>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let served = thread::spawn(move || serve(listener.accept().unwrap().0));
    (port, served)
}

#[test]
fn a_text_never_changes_the_address_that_contains_it() {
    assert_eq!(encoded("team/app"), "team%2Fapp");
    assert_eq!(encoded("a b&c=d?#%è"), "a%20b%26c%3Dd%3F%23%25%C3%A8");
    assert_eq!(encoded("Az09-._~"), "Az09-._~");
}

#[tokio::test]
async fn a_server_that_nobody_vouches_for_receives_nothing() {
    let certified = rcgen::generate_simple_self_signed(["127.0.0.1".to_owned()]).unwrap();
    let key = PrivatePkcs8KeyDer::from(certified.signing_key.serialize_der());
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let config = ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![certified.cert.der().clone()], PrivateKeyDer::from(key))
        .unwrap();
    let (port, received) = listen(move |stream| {
        let connection = ServerConnection::new(Arc::new(config)).unwrap();
        let mut received = Vec::new();
        // La stretta di mano fallisce: qui non arriva nemmeno la prima riga.
        let _ = StreamOwned::new(connection, stream).read_to_end(&mut received);
        received
    });
    let http = HttpClient::new().unwrap();
    let question = Question::new(Method::GET, format!("https://127.0.0.1:{port}/"));
    let error = http.ask(question).await.unwrap_err();
    assert!(
        matches!(error, HostingError::ServerNotTrusted { .. }),
        "{error}"
    );
    assert_eq!(received.join().unwrap(), b"");
}

#[tokio::test]
async fn a_proxy_is_asked_to_reach_the_server() {
    let (port, asked) = listen(|mut stream| {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut first = String::new();
        reader.read_line(&mut first).unwrap();
        stream.write_all(b"HTTP/1.1 200 Ready\r\n\r\n").unwrap();
        first
    });
    let proxies = Matcher::builder().all(format!("http://127.0.0.1:{port}"));
    let mut connector = Connector::through(proxies.build());
    let server = Uri::from_static("https://service.example");
    connector.call(server).await.unwrap();
    let asked = asked.join().unwrap();
    assert!(asked.starts_with("CONNECT service.example:443 "), "{asked}");
}

#[tokio::test]
async fn this_computer_is_reached_without_a_proxy() {
    // Il proxy non c'è: passando da lui non si arriverebbe.
    let proxies = Matcher::builder().all("http://127.0.0.1:1").build();
    let mut connector = Connector::through(proxies);
    let (port, closed) = listen(drop);
    let server: Uri = format!("http://127.0.0.1:{port}").parse().unwrap();
    connector.call(server).await.unwrap();
    closed.join().unwrap();
}
