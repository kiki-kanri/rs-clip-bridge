use std::sync::Arc;

use axum::{
    Router,
    body::Body,
    extract::{
        Path,
        Request,
        State,
    },
    http::{
        StatusCode,
        header::CONTENT_LENGTH,
    },
    middleware::{
        Next,
        from_fn,
    },
    response::{
        IntoResponse,
        Response,
    },
    routing::{
        get,
        post,
    },
};
use futures_util::StreamExt;
use tokio_util::io::ReaderStream;

use super::store::{
    BlobStore,
    UploadError,
};
use crate::auth;

// Enums
impl IntoResponse for UploadError {
    fn into_response(self) -> Response {
        tracing::warn!(
            component = "blobs",
            error = &self as &dyn std::error::Error,
            "upload failed"
        );

        let status = match self {
            Self::Busy => StatusCode::SERVICE_UNAVAILABLE,
            Self::Interrupted(_) => StatusCode::BAD_REQUEST,
            Self::Io(_) => StatusCode::INTERNAL_SERVER_ERROR,
            Self::Stalled => StatusCode::REQUEST_TIMEOUT,
            Self::StorageFull => StatusCode::INSUFFICIENT_STORAGE,
            Self::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
        };

        status.into_response()
    }
}

// Functions
pub(crate) fn router(store: Arc<BlobStore>) -> Router {
    Router::new()
        .route("/blobs", post(upload))
        .route("/blobs/{id}", get(download))
        .route_layer(from_fn(require_auth_key))
        .with_state(store)
}

async fn download(State(store): State<Arc<BlobStore>>, Path(id): Path<String>) -> Response {
    let Some(blob) = store.find_blob(&id) else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let file = match blob.open().await {
        Ok(file) => file,
        Err(error) => {
            tracing::error!(component = "blobs", %error, "failed to open a blob");
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        },
    };

    let content_length = [(CONTENT_LENGTH, blob.size())];
    // The stream owns the blob, so its space stays reserved until the download ends.
    // The default of 4 KiB makes downloads several times slower.
    let body = ReaderStream::with_capacity(file, 64 * 1024).inspect(move |_| {
        let _ = &blob;
    });

    (content_length, Body::from_stream(body)).into_response()
}

async fn require_auth_key(request: Request, next: Next) -> Response {
    let authorized = request
        .headers()
        .get("rs-clip-bridge-auth-key")
        .is_some_and(|auth_key| auth::is_authorized(auth_key.as_bytes()));

    if authorized {
        next.run(request).await
    } else {
        StatusCode::UNAUTHORIZED.into_response()
    }
}

async fn upload(State(store): State<Arc<BlobStore>>, body: Body) -> anyhow::Result<(StatusCode, String), UploadError> {
    let id = store.upload(body.into_data_stream()).await?;
    Ok((StatusCode::CREATED, id))
}
