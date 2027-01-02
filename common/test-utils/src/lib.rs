//! Helpers for testing services through their API, with Keycloak mocked.
//!
//! `test-key.der` was generated for these tests and is used nowhere else.

#![expect(
    clippy::missing_panics_doc,
    reason = "Tests and their helpers panic on failure."
)]

use {
    jsonwebtoken::{Algorithm, EncodingKey, Header, encode},
    rocket::{
        Build, Rocket,
        http::{Header as HttpHeader, Method, Status},
        local::asynchronous::{Client, LocalRequest},
        serde::json::{Value, json},
    },
    std::{
        io::{BufRead as _, BufReader, Write as _},
        net::TcpListener,
        thread::{sleep, spawn},
        time::{Duration, SystemTime, UNIX_EPOCH},
    },
};

/// Keycloak's signing key.
const KEY: &[u8] = include_bytes!("../test-key.der");

/// The public modulus of [`KEY`].
const MODULUS: &str = "pvveUSkOgGSgbAHoiU5loaAoopJ2KGezes7kCLknskZiPVxj8EzKwEtfxlonGEc12vJfS9Xu8EqwUOONyF-S0gNLKFq-_7B3mtCF2ugLV3j-MCJ2aSx1aOHpRFxIaqzuEE2T9hDqtkdMnwqCkYH9ObRpFWgDfR65rGMyUapHHEXG7lV2aDkXDPQzLniqqbHU2KIZ4zeh8x4crWSCUrsOTCJF2mDamT7ZocUIt7cnKr2iPkZ3W4cTjcohiHGakvAp9KxUTcteucesAyWUsT1qG8XIxaJ0OOP6Hs1vB16YyYv2bxpchrQ9NO7x5IEfuDEK0SOWPzjt5ZiKvVZtEWS8VQ";

/// The current Unix timestamp in seconds.
#[inline]
#[must_use]
pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock before epoch")
        .as_secs()
        .try_into()
        .expect("timestamp overflow")
}

/// A mock of Keycloak, and optionally other services, on a local port.
#[derive(Debug)]
pub struct MockServer {
    /// Listener for requests, which wait until [`serve`](Self::serve) is called.
    listener: TcpListener,
    /// Base URL of the server, without a trailing `/`.
    pub url: String,
    /// The Keycloak realm issuer.
    pub issuer: String,
}

impl MockServer {
    /// Reserve a port for the server.
    #[expect(clippy::new_without_default, reason = "It has side effects.")]
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("failed to bind");
        let address = listener.local_addr().expect("no local address");
        let url = format!("http://{address}");
        let issuer = format!("{url}/realms/test");
        Self { listener, url, issuer }
    }

    /// Create an `authorization` header with a valid token from Keycloak, which has `claims` besides the standard ones.
    #[inline]
    #[must_use]
    pub fn authorization(&self, mut claims: Value) -> String {
        claims["iss"] = json!(self.issuer);
        claims["iat"] = json!(now());
        claims["exp"] = json!(now() + 300);
        let header = Header { kid: Some("key".into()), ..Header::new(Algorithm::RS256) };
        let token = encode(&header, &claims, &EncodingKey::from_rsa_der(KEY))
            .expect("failed to sign token");
        format!("Bearer {token}")
    }

    /// Start responding to requests in the background.
    ///
    /// Keycloak waits for `key_delay` before responding with its keys. `other` gives the status and body of responses
    /// to requests that aren't for Keycloak, given their path and `authorization` header.
    #[inline]
    pub fn serve(
        self,
        key_delay: Duration,
        other: impl Fn(&str, Option<&str>) -> (u16, Value) + Send + 'static,
    ) {
        let Self { listener, issuer, .. } = self;
        let certs_url = format!("{issuer}/certs");
        let discovery = json!({ "issuer": issuer, "jwks_uri": certs_url });
        let keys = json!({ "keys": [{ "kid": "key", "kty": "RSA", "alg": "RS256", "use": "sig", "n": MODULUS, "e": "AQAB" }] });

        let _server = spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.expect("failed to accept");
                let head: Vec<_> = BufReader::new(&stream)
                    .lines()
                    .map(|line| line.expect("failed to read"))
                    .take_while(|line| !line.is_empty())
                    .collect();
                let path = head[0].split(' ').nth(1).expect("malformed request");
                let authorization = head.iter().find_map(|line| {
                    let (name, value) = line.split_once(": ")?;
                    name.eq_ignore_ascii_case("authorization").then_some(value)
                });

                let (status, body) = match path {
                    "/realms/test/.well-known/openid-configuration" => (200, discovery.clone()),
                    "/realms/test/certs" => {
                        sleep(key_delay);
                        (200, keys.clone())
                    },
                    _ => other(path, authorization),
                };
                let body = body.to_string();
                write!(
                    stream,
                    "HTTP/1.1 {status} Mock\r\nContent-Type: application/json\r\n\
                     Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len(),
                )
                .expect("failed to respond");
            }
        });
    }
}

/// A service, as used by one logged-in user.
#[derive(Debug)]
pub struct Session {
    /// Client for the service.
    pub client: Client,
    /// The user's `authorization` header.
    pub authorization: String,
}

impl Session {
    /// Start `service` without logging.
    #[inline]
    pub async fn new(service: Rocket<Build>, authorization: String) -> Self {
        let config = service.figment().clone().merge(("log_level", "off"));
        let client = Client::untracked(service.configure(config))
            .await
            .expect("invalid rocket");
        Self { client, authorization }
    }

    /// Prepare a request.
    #[inline]
    #[must_use]
    pub fn request(&self, method: Method, uri: &str) -> LocalRequest<'_> {
        self.client
            .req(method, uri.to_owned())
            .header(HttpHeader::new("authorization", self.authorization.clone()))
    }

    /// Send a request without a body and get the status of the response.
    #[inline]
    pub async fn status(&self, method: Method, uri: &str) -> Status {
        self.request(method, uri).dispatch().await.status()
    }

    /// Get the JSON at `uri`, which must exist.
    #[inline]
    pub async fn get(&self, uri: &str) -> Value {
        let response = self.request(Method::Get, uri).dispatch().await;
        assert_eq!(response.status(), Status::Ok, "GET {uri}");
        response.into_json().await.expect("response is not JSON")
    }
}
