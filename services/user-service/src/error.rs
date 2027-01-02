//! The central [`Error`] type and its methods.

use {
    rocket::{
        Responder, error,
        response::status::{BadRequest, Conflict, Forbidden, NotFound},
        serde::json::Json,
    },
    rocket_okapi::{
        OpenApiError,
        r#gen::OpenApiGenerator,
        okapi::{
            map,
            openapi3::{MediaType, RefOr, Response, Responses},
        },
        response::OpenApiResponderInner,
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
    /// Conflict (HTTP 409).
    Conflict(Conflict<()>),
    /// Body size above allowed limit (HTTP 413).
    #[response(status = 413)]
    PayloadTooLarge(()),
    /// Unrecognized or unallowed media format (HTTP 415).
    #[response(status = 415)]
    UnsupportedMediaType(()),
    /// Internal server error (HTTP 500).
    #[response(status = 500)]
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

    /// Shorthand to construct a [`Conflict`](Self::Conflict).
    pub(crate) const fn conflict() -> Self {
        Self::Conflict(Conflict(()))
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

impl OpenApiResponderInner for Error {
    #[expect(
        clippy::renamed_function_params,
        reason = "`gen` is a reserved keyword, and using a raw identifier specifier is clumsy."
    )]
    #[inline]
    fn responses(generator: &mut OpenApiGenerator) -> Result<Responses, OpenApiError> {
        let object = |desc| {
            RefOr::Object(Response { description: String::from(desc), ..Default::default() })
        };

        let responses = map!(
            "400".into() => RefOr::Object(Response {
                description: "Malformed request.".into(),
                content: map!(
                    "application/json".into() => MediaType {
                        schema: Some(generator.json_schema::<String>()),
                        ..Default::default()
                    }
                ),
                ..Default::default()
            }),
            "403".into() => object("Operation forbidden."),
            "404".into() => object("Resource not found."),
            "409".into() => object("Conflict with the current state."),
            "413".into() => object("Payload too large."),
            "415".into() => object("Unsupported media type."),
            "500".into() => object("Internal server error."),
        );

        Ok(Responses { responses, ..Default::default() })
    }
}
