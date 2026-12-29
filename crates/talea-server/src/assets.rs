//! File dell'interfaccia, incorporati nell'eseguibile. Sono già compressi, e arrivano così al browser.

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::{EmbeddedFile, RustEmbed};

const HOME_PAGE: &str = "index.html";

#[derive(RustEmbed)]
#[folder = "../../ui/dist-compressed"]
struct Interface;

pub async fn serve_file(uri: Uri) -> Response {
    let path = match uri.path().trim_start_matches('/') {
        "" => HOME_PAGE,
        path => path,
    };
    match Interface::get(path) {
        Some(file) => file_response(path, file),
        None if path == HOME_PAGE => {
            let help = "The interface was not built. Run `npm run build:ui` and build again.";
            (StatusCode::SERVICE_UNAVAILABLE, help).into_response()
        }
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

fn file_response(path: &str, file: EmbeddedFile) -> Response {
    // I nomi in `assets/` contengono un'impronta del contenuto: se cambia, cambia il nome.
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let content_type = mime_guess::from_path(path).first_or_octet_stream();
    let mut response = Response::new(Body::from(file.data));
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    headers.insert(header::CONTENT_ENCODING, HeaderValue::from_static("gzip"));
    if let Ok(content_type) = HeaderValue::from_str(content_type.as_ref()) {
        headers.insert(header::CONTENT_TYPE, content_type);
    }
    response
}
