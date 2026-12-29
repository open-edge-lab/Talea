//! Come si arriva a un server: direttamente, o passando dal proxy di questo computer.

use std::error::Error;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use hyper::Uri;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::connect::proxy::{SocksV5, Tunnel};
use hyper_util::client::proxy::matcher::{Intercept, Matcher};
use hyper_util::rt::TokioIo;
use tokio::net::TcpStream;
use tower_service::Service;

type ConnectionError = Box<dyn Error + Send + Sync>;

/// Un server che c'è risponde molto prima.
const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Debug, Clone)]
pub struct Connector {
    proxies: Arc<Matcher>,
    direct: HttpConnector,
}

impl Connector {
    pub fn of_this_computer() -> Self {
        Self::through(Matcher::from_system())
    }

    pub fn through(proxies: Matcher) -> Self {
        let mut direct = HttpConnector::new();
        // La protezione si aggiunge dopo: qui passano anche gli indirizzi `https`.
        direct.enforce_http(false);
        direct.set_connect_timeout(Some(PATIENCE));
        Self {
            proxies: Arc::new(proxies),
            direct,
        }
    }

    /// Niente per questo computer, anche se chi ha configurato il proxy non ci ha pensato.
    fn proxy_to(&self, server: &Uri) -> Option<Intercept> {
        let is_here = server
            .host()
            .is_some_and(|name| ["localhost", "127.0.0.1"].contains(&name));
        self.proxies.intercept(server).filter(|_| !is_here)
    }
}

impl Service<Uri> for Connector {
    type Response = TokioIo<TcpStream>;
    type Error = ConnectionError;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, context: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.direct.poll_ready(context).map_err(Into::into)
    }

    fn call(&mut self, server: Uri) -> Self::Future {
        let proxy = self.proxy_to(&server);
        let mut direct = self.direct.clone();
        Box::pin(async move {
            let Some(proxy) = proxy else {
                return Ok(direct.call(server).await?);
            };
            let address = proxy.uri().clone();
            match address.scheme_str() {
                Some("socks5" | "socks5h") => {
                    let mut tunnel = SocksV5::new(address, direct);
                    if let Some((user, password)) = proxy.raw_auth() {
                        tunnel = tunnel.with_auth(user.to_owned(), password.to_owned());
                    }
                    Ok(tunnel.call(server).await?)
                }
                Some("http") | None => {
                    let mut tunnel = Tunnel::new(address, direct);
                    if let Some(account) = proxy.basic_auth() {
                        tunnel = tunnel.with_auth(account.clone());
                    }
                    Ok(tunnel.call(server).await?)
                }
                Some(other) => Err(format!("{other} proxies are not supported").into()),
            }
        })
    }
}
