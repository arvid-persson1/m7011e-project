//! Image operations.

#![expect(
    unused_results,
    reason = "Violated by `Responder` derive macro expansion."
)]

use {
    crate::error::Error,
    rocket::{
        Responder,
        http::{ContentType, Header},
    },
    rocket_okapi::{
        r#gen::OpenApiGenerator,
        okapi::{
            map,
            openapi3::{MediaType, RefOr, Response, Responses, SchemaObject},
            schemars::schema::{InstanceType, Metadata, SingleOrVec},
        },
        response::OpenApiResponderInner,
    },
};

/// Maximum size in bytes for a user's profile picture.
pub(crate) const MAX_PFP_BYTES: u64 = 2 * 1024 * 1024;
/// Maximum size in bytes for a group's image.
pub(crate) const MAX_GROUP_IMAGE_BYTES: u64 = 4 * 1024 * 1024;

/// Recognized/aLlowed content types for images.
pub(crate) const ALLOWED_CONTENT_TYPES: &[ContentType] =
    &[ContentType::PNG, ContentType::JPEG, ContentType::WEBP];

/// Response type for image endpoints.
#[derive(Responder)]
pub(crate) struct ImageResponse {
    /// Image in bytes.
    data: Vec<u8>,
    /// Content type of the image.
    content_type: ContentType,
    /// Fixed cache header.
    cache: Header<'static>,
}

impl ImageResponse {
    /// Construct an image response from image data and content type.
    ///
    /// # Errors
    ///
    /// - [`UnsupportedMediaType`](Error::UnsupportedMediaType) if the content type is rejected.
    pub(crate) fn new(data: Vec<u8>, content_type: ContentType) -> Result<Self, Error> {
        ALLOWED_CONTENT_TYPES
            .contains(&content_type)
            .then(|| Self {
                data,
                content_type,
                cache: Header::new("Cache-Control", "private, max-age=60"),
            })
            .ok_or_else(Error::unsupported_media_type)
    }
}

impl OpenApiResponderInner for ImageResponse {
    fn responses(_: &mut OpenApiGenerator) -> rocket_okapi::Result<Responses> {
        let schema = SchemaObject {
            instance_type: Some(SingleOrVec::Single(Box::new(InstanceType::String))),
            format: Some("binary".into()),
            metadata: Some(Box::new(Metadata {
                description: Some("Raw image bytes".into()),
                ..Metadata::default()
            })),
            ..Default::default()
        };

        let media_type = MediaType { schema: Some(schema), ..Default::default() };
        let content = map!(
            "image/png".into() => media_type.clone(),
            "image/jpeg".into() => media_type.clone(),
            "image/webp".into() => media_type,
        );

        let responses = map!(
            "200".into() => RefOr::Object(Response {
                description: "Image data in PNG, JPEG, or WebP format".into(),
                content,
                ..Default::default()
            }),
        );

        Ok(Responses { responses, ..Default::default() })
    }
}

/// Convert a content type to its typical file extension as a string if it's one of the allowed types.
///
/// # Errors
///
/// - [`UnsupportedMediaType`](Error::UnsupportedMediaType) if the content type is rejected.
// The `ContentType` API doesn't seem to allow moving the buffer, and SQLx doesn't like `UncasedStr`, so copying into a
// `String` is necessary.
#[expect(clippy::missing_panics_doc, reason = "Shouldn't panic.")]
pub(crate) fn extension(content_type: &ContentType) -> Result<String, Error> {
    ALLOWED_CONTENT_TYPES
        .contains(content_type)
        .then(|| {
            #[expect(
                clippy::unwrap_used,
                reason = "Predefined content types have known extensions."
            )]
            content_type.extension().unwrap().as_str().to_lowercase()
        })
        .ok_or_else(Error::unsupported_media_type)
}

/// Ensure the profile picture's size is in the allowed range.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if the profile picture data is empty.
/// - [`PayloadTooLarge`](Error::PayloadTooLarge) if the profile picture is too large.
pub(crate) fn ensure_pfp_size(size: usize) -> Result<(), Error> {
    if size == 0 {
        return Err(Error::bad_request("empty body"));
    }

    if let Ok(size) = u64::try_from(size)
        && size <= MAX_PFP_BYTES
    {
        Ok(())
    } else {
        Err(Error::payload_too_large())
    }
}

/// Ensure the group image's size is in the allowed range.
///
/// # Errors
///
/// - [`BadRequest`](Error::BadRequest) if the image data is empty.
/// - [`PayloadTooLarge`](Error::PayloadTooLarge) if the image is too large.
pub(crate) fn ensure_group_image_size(size: usize) -> Result<(), Error> {
    if size == 0 {
        return Err(Error::bad_request("empty body"));
    }

    if let Ok(size) = u64::try_from(size)
        && size <= MAX_GROUP_IMAGE_BYTES
    {
        Ok(())
    } else {
        Err(Error::payload_too_large())
    }
}
