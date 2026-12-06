//! The central [`Error`] type and its methods.

use {
    rocket::{
        Responder, error,
        response::status::{BadRequest, Forbidden, NotFound},
        serde::json::Json,
    },
    sqlx::Error as SqlxError,
};

/// The error type returned by all endpoints.
#[derive(Debug, Responder)]
pub(crate) enum Error {
    /// Resource not found (HTTP 404).
    NotFound(NotFound<()>),
    /// Operation forbidden (HTTP 403).
    Forbidden(Forbidden<()>),
    /// Malformed request (HTTP 400).
    BadRequest(BadRequest<Json<String>>),
    /// Body size above allowed limit (HTTP 413).
    PayloadTooLarge(()),
    /// Unrecognized or unallowed media format (HTTP 415).
    UnsupportedMediaType(()),
    /// Internal server error (HTTP 500).
    Internal(()),
}

impl Error {
    /// Shorthand to construct a [`BadRequest`](Self::BadRequest).
    pub(crate) fn bad_request(msg: impl Into<String>) -> Self {
        Self::BadRequest(BadRequest(Json(msg.into())))
    }

    /// Shorthand to construct a [`NotFound`](Self::NotFound).
    pub(crate) const fn not_found() -> Self {
        Self::NotFound(NotFound(()))
    }

    /// Shorthand to construct a [`Forbidden`](Self::Forbidden).
    pub(crate) const fn forbidden() -> Self {
        Self::Forbidden(Forbidden(()))
    }

    /// Shorthand to construct a [`PayloadTooLarge`](Self::PayloadTooLarge).
    pub(crate) const fn payload_too_large() -> Self {
        Self::PayloadTooLarge(())
    }

    /// Shorthand to construct an [`UnsupportedMediaType`](Self::UnsupportedMediaType).
    pub(crate) const fn unsupported_media_type() -> Self {
        Self::UnsupportedMediaType(())
    }

    /// Shorthand to construct an [`Internal`](Self::Internal).
    pub(crate) const fn internal() -> Self {
        Self::Internal(())
    }
}

impl From<SqlxError> for Error {
    fn from(value: SqlxError) -> Self {
        #[expect(clippy::wildcard_enum_match_arm, reason = "Non-exhaustive.")]
        match value {
            SqlxError::RowNotFound => Self::not_found(),
            other => {
                error!("db error: {other}");
                Self::internal()
            },
        }
    }
}
