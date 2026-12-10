//! HTTP client for the HTTP interfaces of a receiver: AppCommand, the status
//! pages and the web interface.
//!
//! Receivers speak plain HTTP on the local network. Some serve the web
//! interface with HTTPS, see [`web_interface_scheme`]. One client keeps a
//! small pool of connections to one receiver and port.

#[cfg(feature = "https")]
mod tls;

use std::error::Error as StdError;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use denon_marantz_shared::host::{UrlHost, bare};
use denon_marantz_shared::time;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::body::Incoming;
use hyper::http::uri::Scheme;
use hyper::{Method, Request, Response, StatusCode, Uri};
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::{Client, Error as ClientError};
use hyper_util::rt::TokioExecutor;
use tokio::time::Instant;
use tracing::{Instrument, Span};

use crate::error::{ConfigRule, Error};
use crate::pacer::{Adaptive, Pacer, Pacing};
use crate::priority::Priority;

/// Settings of an [`HttpClient`].
///
/// For [`AvrBuilder::web_interface_config`], start from
/// [`HttpConfig::web_interface`]. For `DiscoveryConfig::http`, start from
/// [`HttpConfig::description`]. Otherwise start from `HttpConfig::default()`
/// and set the fields you need:
///
/// ```
/// use std::time::Duration;
/// use denon_marantz::HttpConfig;
///
/// let mut config = HttpConfig::default();
/// config.connect_retry = Duration::from_secs(5);
/// assert!(config.check().is_ok());
/// ```
///
/// [`AvrBuilder::web_interface_config`]: crate::AvrBuilder::web_interface_config
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct HttpConfig {
    /// Time allowed to open the TCP connection. With HTTPS, the TLS
    /// handshake is not counted here: `request_timeout` limits it.
    pub connect_timeout: Duration,
    /// Time allowed for a whole request, from sending it until the answer is read.
    /// It includes the connect time. The wait for the pacer and for commands
    /// is not counted.
    pub request_timeout: Duration,
    /// Largest answer that is accepted, in bytes.
    pub max_response_bytes: usize,
    /// Time that an unused connection stays open.
    pub idle_timeout: Duration,
    /// Spacing between requests.
    pub pacing: Pacing,
    /// How long a request tries again when the connection cannot be built,
    /// for example while the network of the caller comes up. The request was
    /// not sent then, so this is safe for commands too. A request that was
    /// sent is never sent again, and a TLS error is not tried again.
    /// [`Duration::ZERO`] (the default) does not try again. The tries stay
    /// within `request_timeout`. A short `connect_timeout` makes a lost
    /// connect attempt end sooner, so that the next try starts sooner.
    pub connect_retry: Duration,
}

/// Pause before the first new try to build a connection. It doubles with each
/// try, up to [`LAST_CONNECT_PAUSE`].
const FIRST_CONNECT_PAUSE: Duration = Duration::from_millis(50);

/// Longest pause between two tries to build a connection.
const LAST_CONNECT_PAUSE: Duration = Duration::from_millis(250);

/// Opens the connections. With the `https` feature, it can also open TLS
/// connections.
#[cfg(feature = "https")]
type Connector = hyper_rustls::HttpsConnector<HttpConnector>;
#[cfg(not(feature = "https"))]
type Connector = HttpConnector;

/// The scheme of the web interface on `port`: HTTPS on port 443 and on ports
/// that end in 443, for example 10443, else HTTP.
///
/// # Errors
///
/// [`Error::InvalidConfig`] with [`ConfigRule::HttpsFeatureOff`] for an HTTPS
/// port without the `https` feature.
pub(crate) const fn web_interface_scheme(port: u16) -> Result<Scheme, Error> {
    if port % 1000 != 443 {
        Ok(Scheme::HTTP)
    } else if cfg!(feature = "https") {
        Ok(Scheme::HTTPS)
    } else {
        Err(Error::InvalidConfig(ConfigRule::HttpsFeatureOff))
    }
}

impl HttpConfig {
    /// The default settings of the requests to the web interface pages, see
    /// [`AvrBuilder::web_interface_config`]. These settings wait 1 second to
    /// connect and 5 seconds for an answer, so a receiver without these
    /// pages costs little time.
    ///
    /// [`AvrBuilder::web_interface_config`]: crate::AvrBuilder::web_interface_config
    #[must_use]
    pub const fn web_interface() -> Self {
        Self {
            connect_timeout: Duration::from_secs(1),
            request_timeout: Duration::from_secs(5),
            max_response_bytes: 256 * 1024,
            idle_timeout: Duration::from_secs(30),
            pacing: Pacing::Fixed {
                interval: Duration::from_millis(50),
            },
            connect_retry: Duration::ZERO,
        }
    }

    /// The default settings of the requests that fetch the device
    /// descriptions in discovery, see `DiscoveryConfig::http`. These settings
    /// wait 5 seconds for an answer and read at most 256 KiB.
    #[must_use]
    pub fn description() -> Self {
        Self {
            request_timeout: Duration::from_secs(5),
            max_response_bytes: 256 * 1024,
            ..Self::default()
        }
    }

    /// Checks the settings. [`HttpClient::new`] does this too.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] if a setting is not valid. The
    /// [`ConfigRule`](crate::ConfigRule) in it names the broken rule.
    pub fn check(&self) -> Result<(), Error> {
        if self.connect_timeout.is_zero()
            || self.request_timeout.is_zero()
            || self.max_response_bytes == 0
        {
            return Err(Error::InvalidConfig(ConfigRule::HttpZeroValue));
        }
        self.pacing.check()
    }

    /// The same settings with another time for a whole request, but not more
    /// than the current one. A zero time gives settings that
    /// [`HttpConfig::check`] refuses.
    #[must_use]
    pub const fn with_request_timeout(mut self, timeout: Duration) -> Self {
        if timeout.as_nanos() < self.request_timeout.as_nanos() {
            self.request_timeout = timeout;
        }
        self
    }
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            connect_timeout: Duration::from_secs(2),
            request_timeout: Duration::from_secs(15),
            max_response_bytes: 4 * 1024 * 1024,
            idle_timeout: Duration::from_secs(30),
            pacing: Pacing::Adaptive(Adaptive::default()),
            connect_retry: Duration::ZERO,
        }
    }
}

/// Connections to one receiver on one port.
#[derive(Debug)]
pub struct HttpClient {
    client: Client<Connector, Full<Bytes>>,
    scheme: Scheme,
    authority: hyper::http::uri::Authority,
    config: HttpConfig,
    pacer: Arc<Pacer>,
    /// Makes the requests wait for the commands, if set.
    priority: Option<Arc<Priority>>,
    /// The requests also wait for the pause after the last command.
    pause: bool,
    /// Span of the request logs.
    span: Span,
}

impl HttpClient {
    /// Creates a client that uses plain HTTP. It does not connect yet. An
    /// IPv6 address in `host` can have brackets. Link-local IPv6 addresses
    /// with a zone, for example `fe80::1%en0`, are not supported.
    ///
    /// # Errors
    ///
    /// Returns [`Error::InvalidConfig`] if a setting is not valid, and
    /// [`Error::InvalidRequest`] if the host is not valid.
    pub fn new(host: &str, port: u16, config: HttpConfig) -> Result<Self, Error> {
        Self::with_scheme(host, port, config, Scheme::HTTP)
    }

    /// Creates a client for the web interface, with the scheme of
    /// [`web_interface_scheme`].
    ///
    /// # Errors
    ///
    /// See [`HttpClient::new`] and [`web_interface_scheme`].
    pub(crate) fn web_interface(host: &str, port: u16, config: HttpConfig) -> Result<Self, Error> {
        Self::with_scheme(host, port, config, web_interface_scheme(port)?)
    }

    fn with_scheme(
        host: &str,
        port: u16,
        config: HttpConfig,
        scheme: Scheme,
    ) -> Result<Self, Error> {
        config.check()?;
        let authority = format!("{}:{port}", UrlHost(bare(host)))
            .parse()
            .map_err(|e| Error::InvalidRequest(format!("host {host:?}: {e}")))?;
        let mut connector = HttpConnector::new();
        connector.set_connect_timeout(Some(config.connect_timeout));
        connector.set_nodelay(true);
        #[cfg(feature = "https")]
        let connector = {
            // HttpConnector refuses https URIs by default. The TLS connector
            // passes them to it.
            connector.enforce_http(false);
            hyper_rustls::HttpsConnector::from((connector, tls::config()))
        };
        let client = Client::builder(TokioExecutor::new())
            .pool_idle_timeout(config.idle_timeout)
            .pool_max_idle_per_host(3)
            .build(connector);
        Ok(Self {
            client,
            scheme,
            authority,
            config,
            pacer: Arc::new(Pacer::new(config.pacing)?),
            priority: None,
            pause: true,
            span: Span::none(),
        })
    }

    /// The requests wait for the commands of `priority`. Commands are sent
    /// with [`HttpClient::command`].
    pub(crate) fn with_priority(mut self, priority: Arc<Priority>) -> Self {
        self.priority = Some(priority);
        self
    }

    /// The request logs are in `span`.
    pub(crate) fn with_span(mut self, span: Span) -> Self {
        self.span = span;
        self
    }

    /// The span of the request logs.
    pub(crate) const fn span(&self) -> &Span {
        &self.span
    }

    /// The settings of this client.
    pub(crate) const fn config(&self) -> HttpConfig {
        self.config
    }

    /// A client that shares the connections, the pacer and the commands of
    /// this one. Its requests wait for the commands, but not for the pause
    /// after them.
    pub(crate) fn without_pause(&self) -> Self {
        Self {
            client: self.client.clone(),
            scheme: self.scheme.clone(),
            authority: self.authority.clone(),
            config: self.config,
            pacer: Arc::clone(&self.pacer),
            priority: self.priority.clone(),
            pause: false,
            span: self.span.clone(),
        }
    }

    /// Host and port of the receiver.
    #[must_use]
    pub fn authority(&self) -> &str {
        self.authority.as_str()
    }

    /// Sends a GET request and returns the body of the answer.
    ///
    /// # Errors
    ///
    /// Returns an error if the request fails, times out, or the receiver
    /// answers with an error status or a body above the limit.
    pub async fn get(&self, path: &str) -> Result<Bytes, Error> {
        self.send(Method::GET, path, Bytes::new()).await
    }

    /// Sends a POST request and returns the body of the answer.
    ///
    /// # Errors
    ///
    /// See [`HttpClient::get`].
    pub async fn post(&self, path: &str, body: Bytes) -> Result<Bytes, Error> {
        self.send(Method::POST, path, body).await
    }

    /// Sends a GET request and reads the answer with `parse`.
    ///
    /// `parse` makes the value from the body, for example
    /// [`DeviceInfo::parse`](denon_marantz_proto::DeviceInfo::parse). Its error
    /// is wrapped in [`Error::Protocol`] with the request.
    ///
    /// # Errors
    ///
    /// See [`HttpClient::get`]. Also returns an error if `parse` does.
    pub async fn get_parsed<T>(
        &self,
        path: &str,
        parse: impl FnOnce(&[u8]) -> Result<T, denon_marantz_proto::Error>,
    ) -> Result<T, Error> {
        let body = self.get(path).await?;
        parse(&body).map_err(|source| Error::Protocol {
            request: self.describe(&Method::GET, path),
            source,
        })
    }

    /// Sends a POST request and reads the answer with `parse`.
    ///
    /// # Errors
    ///
    /// See [`HttpClient::get_parsed`].
    pub async fn post_parsed<T>(
        &self,
        path: &str,
        body: Bytes,
        parse: impl FnOnce(&[u8]) -> Result<T, denon_marantz_proto::Error>,
    ) -> Result<T, Error> {
        let answer = self.post(path, body).await?;
        parse(&answer).map_err(|source| Error::Protocol {
            request: self.describe(&Method::POST, path),
            source,
        })
    }

    /// Sends a command as a GET request. Unlike the other requests, it does
    /// not wait for the commands. The caller holds the turn of the command.
    pub(crate) async fn command(&self, path: &str) -> Result<Bytes, Error> {
        self.pacer.wait().await;
        self.timed(Method::GET, path, Bytes::new()).await
    }

    async fn send(&self, method: Method, path: &str, body: Bytes) -> Result<Bytes, Error> {
        self.wait_turn().await;
        self.timed(method, path, body).await
    }

    /// Waits for the pacer and, if set, for the commands. A command that comes
    /// while the request waits for the pacer goes first, and the request
    /// leaves the time of the pacer to it.
    async fn wait_turn(&self) {
        let Some(priority) = &self.priority else {
            return self.pacer.wait().await;
        };
        loop {
            priority.read(self.pause).await;
            let allowed = || priority.read_allowed(self.pause);
            if self.pacer.wait_if(allowed).await {
                return;
            }
        }
    }

    /// As [`HttpClient::limited`], in the span of the client.
    async fn timed(&self, method: Method, path: &str, body: Bytes) -> Result<Bytes, Error> {
        self.limited(method, path, body)
            .instrument(self.span.clone())
            .await
    }

    /// Sends a request with the time limit.
    async fn limited(&self, method: Method, path: &str, body: Bytes) -> Result<Bytes, Error> {
        tracing::trace!(host = self.authority(), %method, path, "request");
        let result = tokio::time::timeout(
            self.config.request_timeout,
            self.exchange(&method, path, body),
        )
        .await
        .unwrap_or_else(|_| {
            Err(Error::Timeout {
                request: self.describe(&method, path),
                limit: self.config.request_timeout,
                // The limit can end a connect too, but it is not known which.
                sent: true,
            })
        });
        match result {
            Ok((answer, try_started)) => {
                // From the try that worked: the tries before it say nothing
                // about the speed of the receiver.
                self.pacer.record_latency(try_started);
                Ok(answer)
            }
            Err(error) => {
                tracing::debug!(host = self.authority(), %method, path, %error, "request failed");
                Err(error)
            }
        }
    }

    /// The answer, and when the try that got it started.
    async fn exchange(
        &self,
        method: &Method,
        path: &str,
        body: Bytes,
    ) -> Result<(Bytes, Instant), Error> {
        let uri = Uri::builder()
            .scheme(self.scheme.clone())
            .authority(self.authority.clone())
            .path_and_query(path)
            .build()
            .map_err(|e| invalid_path(path, &e))?;
        let (response, try_started) = self.request(method, path, &uri, body).await?;
        let status = response.status();
        if !status.is_success() {
            let request = self.describe(method, path);
            return Err(if status == StatusCode::FORBIDDEN {
                Error::Forbidden { request }
            } else {
                Error::Status {
                    request,
                    status: status.as_u16(),
                }
            });
        }
        let limit = self.config.max_response_bytes;
        let collected = Limited::new(response.into_body(), limit)
            .collect()
            .await
            .map_err(|e| self.classify_body(e, method, path))?;
        Ok((collected.to_bytes(), try_started))
    }

    /// Sends the request. A connection that cannot be built is tried again
    /// within [`HttpConfig::connect_retry`]. Also returns when the try that
    /// worked started.
    async fn request(
        &self,
        method: &Method,
        path: &str,
        uri: &Uri,
        body: Bytes,
    ) -> Result<(Response<Incoming>, Instant), Error> {
        let deadline = time::from_now(self.config.connect_retry);
        let mut pause = FIRST_CONNECT_PAUSE;
        loop {
            let request = Request::builder()
                .method(method.clone())
                .uri(uri.clone())
                .body(Full::new(body.clone()))
                .map_err(|e| invalid_path(path, &e))?;
            let try_started = Instant::now();
            match self.client.request(request).await {
                Ok(response) => return Ok((response, try_started)),
                // The request was not sent, so it can be sent again. A TLS
                // error would come again.
                Err(error)
                    if error.is_connect()
                        && time::from_now(pause) <= deadline
                        && !causes(&error).any(is_tls) =>
                {
                    tracing::debug!(host = self.authority(), %method, path, %error, "no connection, trying again");
                    tokio::time::sleep(pause).await;
                    pause = (pause * 2).min(LAST_CONNECT_PAUSE);
                }
                Err(error) => return Err(self.classify(error, method, path)),
            }
        }
    }

    fn describe(&self, method: &Method, path: &str) -> String {
        format!("{method} {}://{}{path}", self.scheme, self.authority)
    }

    fn classify(&self, error: ClientError, method: &Method, path: &str) -> Error {
        enum Kind {
            Timeout,
            Invalid,
        }

        let request = self.describe(method, path);
        // A connect error means that nothing was written.
        let sent = !error.is_connect();
        let kind = causes(&error).find_map(|cause| {
            if let Some(io) = cause.downcast_ref::<io::Error>()
                && io.kind() == io::ErrorKind::TimedOut
            {
                return Some(Kind::Timeout);
            }
            // A connection that is closed before the answer is a network
            // error, so that another try is made. A garbled answer and a
            // TLS error are not.
            let invalid = is_tls(cause)
                || cause
                    .downcast_ref::<hyper::Error>()
                    .is_some_and(|hyper| hyper.is_parse() || hyper.is_parse_status());
            invalid.then_some(Kind::Invalid)
        });
        match kind {
            // A timeout of the socket after the connect: the request limit
            // is the one that applies.
            Some(Kind::Timeout) => Error::Timeout {
                request,
                limit: if sent {
                    self.config.request_timeout
                } else {
                    self.config.connect_timeout
                },
                sent,
            },
            Some(Kind::Invalid) => Error::InvalidResponse {
                request,
                source: Box::new(error),
            },
            None => Error::Network {
                request,
                source: Box::new(error),
                sent,
            },
        }
    }

    fn classify_body(
        &self,
        error: Box<dyn StdError + Send + Sync>,
        method: &Method,
        path: &str,
    ) -> Error {
        let request = self.describe(method, path);
        if error.downcast_ref::<LengthLimitError>().is_some() {
            return Error::ResponseTooLarge {
                request,
                limit: self.config.max_response_bytes,
            };
        }
        match error.downcast::<hyper::Error>() {
            Ok(hyper) if hyper.is_incomplete_message() || hyper.is_parse() => {
                Error::InvalidResponse {
                    request,
                    source: hyper,
                }
            }
            Ok(hyper) => Error::Network {
                request,
                source: hyper,
                sent: true,
            },
            Err(other) => Error::Network {
                request,
                source: other,
                sent: true,
            },
        }
    }
}

/// `error` and the chain of its sources.
fn causes<'a>(
    error: &'a (dyn StdError + 'static),
) -> impl Iterator<Item = &'a (dyn StdError + 'static)> {
    std::iter::successors(Some(error), |&cause| cause.source())
}

/// Returns true if `cause` is a TLS error. An [`io::Error`] that holds
/// another error does not give it as its source, so this also looks inside.
#[cfg(feature = "https")]
fn is_tls(mut cause: &(dyn StdError + 'static)) -> bool {
    loop {
        if cause.is::<rustls::Error>() {
            return true;
        }
        match cause
            .downcast_ref::<io::Error>()
            .and_then(io::Error::get_ref)
        {
            Some(inner) => cause = inner,
            None => return false,
        }
    }
}

#[cfg(not(feature = "https"))]
const fn is_tls(_cause: &(dyn StdError + 'static)) -> bool {
    false
}

fn invalid_path(path: &str, error: &dyn std::fmt::Display) -> Error {
    Error::InvalidRequest(format!("path {path:?}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_valid() {
        assert!(HttpConfig::default().check().is_ok());
        assert!(HttpConfig::web_interface().check().is_ok());
        assert!(HttpConfig::description().check().is_ok());
    }

    #[test]
    fn zero_values_are_refused() {
        let changes: [fn(&mut HttpConfig); 3] = [
            |c| c.connect_timeout = Duration::ZERO,
            |c| c.request_timeout = Duration::ZERO,
            |c| c.max_response_bytes = 0,
        ];
        for change in changes {
            let mut config = HttpConfig::default();
            change(&mut config);
            assert!(matches!(
                config.check(),
                Err(Error::InvalidConfig(ConfigRule::HttpZeroValue))
            ));
        }
        let config = HttpConfig {
            request_timeout: Duration::ZERO,
            ..HttpConfig::default()
        };
        assert!(matches!(
            HttpClient::new("127.0.0.1", 80, config),
            Err(Error::InvalidConfig(ConfigRule::HttpZeroValue))
        ));
    }

    #[test]
    fn https_is_used_on_ports_that_end_in_443() {
        for port in [80, 8080, 11080, 4430, 44] {
            assert_eq!(
                web_interface_scheme(port).ok(),
                Some(Scheme::HTTP),
                "{port}"
            );
        }
        for port in [443, 8443, 10443] {
            let scheme = web_interface_scheme(port);
            if cfg!(feature = "https") {
                assert_eq!(scheme.ok(), Some(Scheme::HTTPS), "{port}");
            } else {
                assert!(matches!(
                    scheme,
                    Err(Error::InvalidConfig(ConfigRule::HttpsFeatureOff))
                ));
            }
        }
    }

    #[cfg(feature = "https")]
    #[tokio::test]
    async fn a_tls_error_is_an_invalid_response_and_is_not_tried_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        use denon_marantz_shared::tcp;
        use tokio::io::AsyncReadExt;

        // Answers the TLS hello with plain HTTP, so the handshake fails.
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let connections = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&connections);
        let server = tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                counter.fetch_add(1, Ordering::Relaxed);
                let mut hello = [0_u8; 1024];
                let _ = socket.read(&mut hello).await;
                let answer = b"HTTP/1.1 400 Bad Request\r\n\r\n";
                let _ = tcp::write_all(&mut socket, answer, Duration::from_secs(1)).await;
                tcp::close(socket).await;
            }
        });
        let config = HttpConfig {
            connect_retry: Duration::from_millis(500),
            ..HttpConfig::default()
        };
        let client = HttpClient::with_scheme("127.0.0.1", port, config, Scheme::HTTPS).unwrap();
        let error = client.get("/x").await.unwrap_err();
        server.abort();
        assert!(matches!(error, Error::InvalidResponse { .. }), "{error:?}");
        assert!(!error.is_not_sent());
        assert_eq!(connections.load(Ordering::Relaxed), 1);
    }
}
