//! The web interface, embedded into the program.

use std::sync::LazyLock;

use axum::body::Body;
use axum::http::{StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use owo_git_domain::release::{CODE_NAME, own};
use rust_embed::RustEmbed;

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct Assets;

/// When this build was made, and from which commit. The build of the page writes
/// it, see `web/vite.config.ts`.
pub fn build() -> &'static str {
    static BUILD: LazyLock<String> = LazyLock::new(|| {
        let file = Assets::get("build.txt");
        let text = file.map(|file| String::from_utf8_lossy(&file.data).trim().to_owned());
        text.unwrap_or_else(|| "without a page".to_owned())
    });
    &BUILD
}

/// Such as `1.0.0 Big Bang (build 202612251708-6f8c721c)`.
pub fn version() -> &'static str {
    static VERSION: LazyLock<String> =
        LazyLock::new(|| format!("{} {CODE_NAME} (build {})", own(), build()));
    &VERSION
}

pub async fn serve(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let page = path.is_empty() || path == crate::window::PAGE;
    let path = if page { "index.html" } else { path };
    let Some(file) = Assets::get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // Names in `assets/` contain a hash of the content.
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let kind = mime_guess::from_path(path).first_or_octet_stream();
    Response::builder()
        .header(header::CONTENT_TYPE, kind.as_ref())
        .header(header::CACHE_CONTROL, cache)
        .body(Body::from(file.data))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}
