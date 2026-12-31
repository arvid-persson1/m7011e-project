//! Access to the user service, which owns users, groups and membership.
//!
//! Requests are made on behalf of the caller by forwarding their `authorization` header, so the user service applies
//! its own visibility rules.

use {
    crate::error::Error,
    reqwest::{Client, StatusCode, header::AUTHORIZATION},
    rocket::{
        Request, State, async_trait, error,
        http::Status,
        request::{FromRequest, Outcome},
        serde::{Deserialize, de::DeserializeOwned, json::from_slice, uuid::Uuid},
    },
    rocket_okapi::{
        r#gen::OpenApiGenerator,
        request::{OpenApiFromRequest, RequestHeaderInput},
    },
    std::time::Duration,
};

/// Shared HTTP client for the user service, managed by Rocket.
pub(crate) struct UserServiceClient {
    /// Base URL of the user service.
    base_url: String,
    /// The underlying HTTP client.
    http: Client,
}

impl UserServiceClient {
    /// Construct a client for the user service at `base_url`.
    ///
    /// Trailing `/` are removed, since request paths are appended with a leading `/`. Requests time out, so a hanging
    /// user service fails requests with 500 instead of hanging them too.
    ///
    /// # Panics
    ///
    /// Panics if the HTTP client cannot be initialized, which only happens if the TLS backend fails.
    pub(crate) fn new(mut base_url: String) -> Self {
        base_url.truncate(base_url.trim_end_matches('/').len());
        let http = Client::builder()
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(5))
            .build()
            .expect("failed to initialize HTTP client");
        Self { base_url, http }
    }
}

/// Request guard giving access to the user service on behalf of the caller.
pub(crate) struct UserService<'r> {
    /// The shared client.
    client: &'r UserServiceClient,
    /// The caller's `authorization` header, forwarded as-is.
    authorization: &'r str,
}

#[async_trait]
impl<'r> FromRequest<'r> for UserService<'r> {
    type Error = ();

    async fn from_request(request: &'r Request<'_>) -> Outcome<Self, Self::Error> {
        let Outcome::Success(client) = request.guard::<&State<UserServiceClient>>().await else {
            return Outcome::Error((Status::InternalServerError, ()));
        };

        let Some(authorization) = request.headers().get_one("authorization") else {
            return Outcome::Error((Status::Unauthorized, ()));
        };

        Outcome::Success(Self { client: client.inner(), authorization })
    }
}

impl<'r> OpenApiFromRequest<'r> for UserService<'r> {
    /// Adds nothing to the spec: the forwarded `authorization` header is already documented by
    /// [`Authenticated`](auth::Authenticated), which every route using this guard also requires.
    fn from_request_input(
        _: &mut OpenApiGenerator,
        _: String,
        _: bool,
    ) -> rocket_okapi::Result<RequestHeaderInput> {
        Ok(RequestHeaderInput::None)
    }
}

impl UserService<'_> {
    /// Perform a `GET` request to `path` on the user service and return the body of a successful response.
    ///
    /// # Errors
    ///
    /// - [`Forbidden`](Error::Forbidden) if the user service responds with 403.
    /// - [`NotFound`](Error::NotFound) if the user service responds with 404.
    /// - [`Internal`](Error::Internal) if the request fails or the user service responds otherwise unsuccessfully.
    async fn get(&self, path: &str) -> Result<Vec<u8>, Error> {
        let internal = |err| {
            error!("user service request to {path} failed: {err}");
            Error::internal()
        };

        let response = self
            .client
            .http
            .get(format!("{}{path}", self.client.base_url))
            .header(AUTHORIZATION, self.authorization)
            .send()
            .await
            .map_err(internal)?;

        match response.status() {
            status if status.is_success() => {
                response.bytes().await.map(Vec::from).map_err(internal)
            },
            StatusCode::FORBIDDEN => Err(Error::forbidden()),
            StatusCode::NOT_FOUND => Err(Error::not_found()),
            status => {
                error!("user service request to {path} failed: {status}");
                Err(Error::internal())
            },
        }
    }

    /// Perform a `GET` request like [`get`](Self::get) and parse the response as JSON.
    ///
    /// # Errors
    ///
    /// - [`Internal`](Error::Internal) if the response is malformed.
    /// - Any error returned by [`get`](Self::get).
    async fn get_json<T>(&self, path: &str) -> Result<T, Error>
    where
        T: DeserializeOwned,
    {
        let body = self.get(path).await?;
        from_slice(&body).map_err(|err| {
            error!("malformed response from user service: {err}");
            Error::internal()
        })
    }

    /// Get the IDs of all groups the caller is a member of.
    ///
    /// # Errors
    ///
    /// - [`Internal`](Error::Internal) if the user service cannot be reached or responds unexpectedly.
    pub(crate) async fn groups(&self) -> Result<Vec<Uuid>, Error> {
        /// Relevant part of an entry returned by the user service's `GET /api/groups`.
        #[derive(Deserialize)]
        struct GroupEntry {
            /// The group ID.
            id: Uuid,
        }

        let groups: Vec<GroupEntry> = self.get_json("/api/groups").await?;
        Ok(groups.into_iter().map(|GroupEntry { id }| id).collect())
    }

    /// Ensure the caller is a member of `group_id`.
    ///
    /// # Errors
    ///
    /// - [`Forbidden`](Error::Forbidden) if they aren't a member.
    /// - [`Internal`](Error::Internal) if the user service cannot be reached or responds unexpectedly.
    pub(crate) async fn ensure_member(&self, group_id: Uuid) -> Result<(), Error> {
        self.groups()
            .await?
            .contains(&group_id)
            .ok_or_else(Error::forbidden)
    }

    /// Ensure `user_id` is an admin of `group_id`, which the caller must be a member of.
    ///
    /// The group's owner is an admin too, unless they have given up that role.
    ///
    /// # Errors
    ///
    /// - [`Forbidden`](Error::Forbidden) if they aren't an admin, or the caller isn't a member.
    /// - [`Internal`](Error::Internal) if the user service cannot be reached or responds unexpectedly.
    pub(crate) async fn ensure_admin(&self, user_id: Uuid, group_id: Uuid) -> Result<(), Error> {
        /// A role in a group, as defined by the user service.
        #[derive(PartialEq, Eq, Deserialize)]
        enum Role {
            /// A regular member.
            Member,
            /// An administrator.
            Admin,
        }

        /// Relevant part of an entry returned by the user service's `GET /api/group/<group_id>/members`.
        #[derive(Deserialize)]
        struct MemberEntry {
            /// The user ID.
            user_id: Uuid,
            /// The user's role in the group.
            role: Role,
        }

        let members: Vec<MemberEntry> = self
            .get_json(&format!("/api/group/{group_id}/members"))
            .await?;
        members
            .iter()
            .any(|member| member.user_id == user_id && member.role == Role::Admin)
            .ok_or_else(Error::forbidden)
    }

    /// Ensure `viewer` (the caller) can see `target`.
    ///
    /// Users can of course see themselves, or else any user they share a group with.
    ///
    /// # Errors
    ///
    /// - [`Forbidden`](Error::Forbidden) if they are different and do not share a group.
    /// - [`NotFound`](Error::NotFound) if `target` does not exist.
    /// - [`Internal`](Error::Internal) if the user service cannot be reached or responds unexpectedly.
    pub(crate) async fn ensure_can_see(&self, viewer: Uuid, target: Uuid) -> Result<(), Error> {
        if viewer == target {
            Ok(())
        } else {
            self.get(&format!("/api/user/{target}")).await.map(|_| ())
        }
    }
}
