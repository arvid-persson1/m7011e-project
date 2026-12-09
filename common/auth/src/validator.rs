//! Token validation against an OIDC provider's published signing keys.

use {
    jsonwebtoken::{
        Algorithm, DecodingKey, Validation, decode, decode_header,
        errors::Error as JwtError,
        jwk::{JwkSet, PublicKeyUse},
    },
    reqwest::Client,
    rocket::serde::{Deserialize, de::DeserializeOwned},
    std::{
        collections::HashMap,
        fmt::{Debug, Formatter, Result as FmtResult},
        sync::{PoisonError, RwLock},
        time::{Duration, Instant},
    },
    tokio::sync::Mutex,
};

/// How long to wait for a connection to the provider.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// How long to wait for a whole request to the provider.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(5);

/// Minimum time between key refreshes.
///
/// A token naming an unknown key triggers a refresh, so keys rotated by the provider are picked up. The key ID is in
/// the token's unsigned header, so without this limit anyone could make every request fetch the keys.
const MIN_REFRESH_INTERVAL: Duration = Duration::from_secs(30);

/// Validates tokens issued by one OIDC provider for one audience.
///
/// Construct with [`validator`](fn@crate::validator) and manage it with Rocket.
pub struct Validator {
    /// Client for requests to the provider, with timeouts.
    http: Client,
    /// Where the provider publishes its signing keys.
    jwks_uri: String,
    /// Checks applied to every token.
    validation: Validation,
    /// Signing keys by key ID.
    keys: RwLock<HashMap<String, DecodingKey>>,
    /// When the keys were last fetched. Held while fetching, so concurrent requests share one refresh.
    last_refresh: Mutex<Instant>,
}

impl Debug for Validator {
    #[inline]
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        // Keys are shown by ID only, as `DecodingKey` isn't `Debug`.
        let keys = self.keys.read().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("Validator")
            .field("jwks_uri", &self.jwks_uri)
            .field("validation", &self.validation)
            .field("key_ids", &keys.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

/// Errors that can occur while constructing a [`Validator`].
#[derive(Debug)]
pub enum SetupError {
    /// A request to the provider failed, or its response was malformed.
    Request(reqwest::Error),
    /// The provider reports a different issuer than configured.
    IssuerMismatch {
        /// The configured issuer.
        expected: String,
        /// The issuer in the provider's discovery document.
        found: String,
    },
}

impl From<reqwest::Error> for SetupError {
    #[inline]
    fn from(value: reqwest::Error) -> Self {
        Self::Request(value)
    }
}

/// Errors that can occur while validating a token.
#[derive(Debug)]
pub enum ValidationError {
    /// The token's header names no key, so its signature cannot be checked.
    MissingKeyId,
    /// The token names a key the provider doesn't publish, and the keys were refreshed too recently to try again.
    UnknownKey,
    /// Fetching the provider's keys failed.
    KeyFetch(reqwest::Error),
    /// The token is malformed, its signature is invalid, or a required claim is missing or wrong.
    Invalid(JwtError),
    /// The token is not an access token (`typ` other than `Bearer`), e.g. an ID token.
    WrongType(String),
}

/// A token's claims, with the token type checked by [`Validator::validate`] itself.
#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
struct Typed<T> {
    /// Token type; `Bearer` for access tokens.
    typ: String,
    /// The remaining claims.
    #[serde(flatten)]
    claims: T,
}

/// The relevant part of the provider's discovery document.
#[derive(Deserialize)]
#[serde(crate = "rocket::serde")]
struct Discovery {
    /// The issuer identifier, which tokens' `iss` must match.
    issuer: String,
    /// Where the provider publishes its signing keys.
    jwks_uri: String,
}

/// Construct a validator through OIDC discovery, fetching the initial key set.
///
/// `issuer_url` is the realm issuer, e.g. `https://keycloak.example.com/realms/my-realm`. Trailing `/` are removed,
/// since the token's `iss` claim must match it exactly. `audience` is the client ID tokens must be issued for (`aud`).
///
/// # Errors
///
/// Fails if a request to the provider fails or times out, a response is malformed, or the provider reports a different
/// issuer.
#[inline]
pub async fn validator(mut issuer_url: String, audience: String) -> Result<Validator, SetupError> {
    issuer_url.truncate(issuer_url.trim_end_matches('/').len());

    let http = Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build()?;

    let discovery: Discovery = http
        .get(format!("{issuer_url}/.well-known/openid-configuration"))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    if discovery.issuer != issuer_url {
        return Err(SetupError::IssuerMismatch { expected: issuer_url, found: discovery.issuer });
    }

    let validator = Validator::new(
        http,
        discovery.jwks_uri,
        &issuer_url,
        &audience,
        HashMap::new(),
    );
    let keys = validator.fetch_keys().await?;
    *validator
        .keys
        .write()
        .unwrap_or_else(PoisonError::into_inner) = keys;

    Ok(validator)
}

impl Validator {
    /// Construct a validator with the given keys, considered just fetched.
    fn new(
        http: Client,
        jwks_uri: String,
        issuer: &str,
        audience: &str,
        keys: HashMap<String, DecodingKey>,
    ) -> Self {
        let mut validation = Validation::new(Algorithm::RS256);
        validation.set_issuer(&[issuer]);
        validation.set_audience(&[audience]);
        // Without this, `iss` and `aud` would only be checked when present.
        validation.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);

        Self {
            http,
            jwks_uri,
            validation,
            keys: RwLock::new(keys),
            last_refresh: Mutex::new(Instant::now()),
        }
    }

    /// Validate `token` and decode its claims.
    ///
    /// The signature must be RS256 with one of the provider's keys, `exp` must not have passed (60 s leeway),
    /// `iss`, `aud` and `sub` must be present, with `iss` and `aud` as configured, and `typ` must be `Bearer`: only
    /// access tokens are accepted, not ID or refresh tokens.
    ///
    /// # Errors
    ///
    /// Fails if the token is invalid, or its key is unknown and cannot be fetched.
    #[inline]
    pub async fn validate<T>(&self, token: &str) -> Result<T, ValidationError>
    where
        T: DeserializeOwned,
    {
        let Some(kid) = decode_header(token).map_err(ValidationError::Invalid)?.kid else {
            return Err(ValidationError::MissingKeyId);
        };
        let key = self.key(&kid).await?;

        let Typed { typ, claims } = decode::<Typed<T>>(token, &key, &self.validation)
            .map_err(ValidationError::Invalid)?
            .claims;

        if typ == "Bearer" {
            Ok(claims)
        } else {
            Err(ValidationError::WrongType(typ))
        }
    }

    /// Get the key with ID `kid`, refreshing the keys if it is unknown and the last refresh is old enough.
    ///
    /// # Errors
    ///
    /// - [`UnknownKey`](ValidationError::UnknownKey) if the key is unknown, even after a refresh.
    /// - [`KeyFetch`](ValidationError::KeyFetch) if the refresh fails.
    async fn key(&self, kid: &str) -> Result<DecodingKey, ValidationError> {
        if let Some(key) = self.cached(kid) {
            return Ok(key);
        }

        let mut last_refresh = self.last_refresh.lock().await;

        // Another request may have refreshed the keys while this one waited.
        if let Some(key) = self.cached(kid) {
            return Ok(key);
        }

        if last_refresh.elapsed() < MIN_REFRESH_INTERVAL {
            return Err(ValidationError::UnknownKey);
        }

        // Counted before fetching, so failed fetches are rate-limited too.
        *last_refresh = Instant::now();
        let keys = self.fetch_keys().await.map_err(ValidationError::KeyFetch)?;
        *self.keys.write().unwrap_or_else(PoisonError::into_inner) = keys;
        drop(last_refresh);

        self.cached(kid).ok_or(ValidationError::UnknownKey)
    }

    /// Get the cached key with ID `kid`.
    fn cached(&self, kid: &str) -> Option<DecodingKey> {
        self.keys
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(kid)
            .cloned()
    }

    /// Fetch the provider's signing keys.
    ///
    /// Keys without an ID, keys for encryption, and keys that cannot be used for verification are skipped.
    ///
    /// # Errors
    ///
    /// Fails if the request fails or times out, or the response is malformed.
    async fn fetch_keys(&self) -> Result<HashMap<String, DecodingKey>, reqwest::Error> {
        let set: JwkSet = self
            .http
            .get(&self.jwks_uri)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;

        Ok(signing_keys(&set))
    }
}

/// The keys in `set` usable for verifying signatures, by key ID.
fn signing_keys(set: &JwkSet) -> HashMap<String, DecodingKey> {
    set.keys
        .iter()
        .filter(|jwk| jwk.common.public_key_use != Some(PublicKeyUse::Encryption))
        .filter_map(|jwk| {
            let kid = jwk.common.key_id.clone()?;
            DecodingKey::from_jwk(jwk).ok().map(|key| (kid, key))
        })
        .collect()
}
