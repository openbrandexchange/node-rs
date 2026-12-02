//! Embedded static build of the Open Brand Exchange web UI (`admin-ui`),
//! packaged as a reusable Apache-2.0 crate so both `node-rs` and external
//! Rust portals can serve the exact same retailer portal and brand admin SPA.

use std::borrow::Cow;

use axum::body::Body;
use axum::http::{HeaderMap, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::Embed;

#[derive(Embed)]
#[folder = "dist/"]
struct Dist;

/// Reads one file from the bundled `admin-ui` build (for example
/// `"locales/nl.json"` or `"index.html"`).
pub fn dist_file(name: &str) -> Option<Cow<'static, [u8]>> {
    Dist::get(name).map(|f| f.data)
}

/// Returns the `openbrandexchange/admin-ui` commit SHA recorded when this bundle
/// was vendored, if present.
pub fn admin_ui_commit() -> Option<String> {
    let bytes = dist_file("ADMIN_UI_COMMIT")?;
    let s = std::str::from_utf8(&bytes).ok()?.trim();
    (!s.is_empty()).then(|| s.to_owned())
}

/// Normalizes a sub-path base href to start and end with `/` (e.g. `""` or
/// `"/"` becomes `"/"`; `"portal"` or `"/portal"` becomes `"/portal/"`).
pub fn normalize_base_href(base_href: &str) -> String {
    let trimmed = base_href.trim().trim_matches('/');
    if trimmed.is_empty() {
        "/".to_owned()
    } else {
        format!("/{trimmed}/")
    }
}

/// Returns `index.html` with `<base href="/" />` rewritten to `base_href`.
pub fn index_html(base_href: &str) -> Option<String> {
    let bytes = dist_file("index.html")?;
    let html = std::str::from_utf8(&bytes).ok()?;
    let base = normalize_base_href(base_href);
    if base == "/" {
        return Some(html.to_owned());
    }
    let replacement = format!(r#"<base href="{base}" />"#);
    if html.contains(r#"<base href="/" />"#) {
        Some(html.replacen(r#"<base href="/" />"#, &replacement, 1))
    } else if html.contains(r#"<base href="/">"#) {
        Some(html.replacen(r#"<base href="/">"#, &replacement, 1))
    } else {
        Some(html.to_owned())
    }
}

fn static_file(name: &str, cache: &str) -> Option<Response> {
    let f = Dist::get(name)?;
    let mime = mime_guess::from_path(name).first_or_octet_stream();
    Some(
        axum::http::Response::builder()
            .header(header::CONTENT_TYPE, mime.as_ref())
            .header(header::CACHE_CONTROL, cache)
            .body(Body::from(f.data.into_owned()))
            .expect("valid static response headers"),
    )
}

fn html_index_response(base_href: &str) -> Response {
    match index_html(base_href) {
        Some(html) => axum::http::Response::builder()
            .header(header::CONTENT_TYPE, "text/html; charset=utf-8")
            .header(header::CACHE_CONTROL, "no-cache")
            .body(Body::from(html))
            .expect("valid index response headers"),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

/// Serves the bundled OBX portal SPA mounted at the root (`/`).
///
/// Only `GET` and `HEAD` are accepted; other methods return `405 Method Not
/// Allowed`. Missing files under `/assets/` or `/locales/` return `404` rather
/// than falling back to `index.html`.
pub fn serve(method: Method, uri: Uri, headers: HeaderMap) -> Response {
    serve_under("/", method, uri, headers)
}

/// Serves the bundled OBX portal SPA mounted under `base_href` (for example
/// `"/portal/"`), stripping the mount prefix when present and rewriting
/// `<base href="/" />` in `index.html`.
pub fn serve_under(base_href: &str, method: Method, uri: Uri, headers: HeaderMap) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }

    let base = normalize_base_href(base_href);
    let raw_path = uri.path();
    let rel_path = if base == "/" {
        raw_path
    } else {
        let trimmed_base = base.trim_end_matches('/');
        if raw_path == trimmed_base {
            "/"
        } else if let Some(rest) = raw_path.strip_prefix(trimmed_base)
            && rest.starts_with('/')
        {
            rest
        } else {
            raw_path
        }
    };

    if rel_path.starts_with("/.well-known/") {
        return StatusCode::NOT_FOUND.into_response();
    }

    let segs: Vec<&str> = rel_path
        .split('/')
        .filter(|s| !s.is_empty() && *s != ".")
        .collect();
    if segs.contains(&"..") {
        return StatusCode::NOT_FOUND.into_response();
    }

    let name = segs.join("/");
    if !name.is_empty() && name != "index.html" {
        let cache = if name.starts_with("assets/") {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        };
        if let Some(r) = static_file(&name, cache) {
            return r;
        }
        let build = name.starts_with("assets/") || name.starts_with("locales/");
        let accept = headers
            .get(header::ACCEPT)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("");
        let has_ext = segs.last().is_some_and(|s| s.contains('.'));
        if build || (has_ext && !accept.contains("text/html")) {
            return StatusCode::NOT_FOUND.into_response();
        }
    }

    html_index_response(&base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::BodyExt;

    #[test]
    fn embeds_index_and_locales() {
        assert!(dist_file("index.html").is_some());
        assert!(dist_file("locales/nl.json").is_some());
        assert!(dist_file("locales/en.json").is_some());
    }

    #[test]
    fn rewrites_base_href_for_subpaths() {
        assert_eq!(normalize_base_href(""), "/");
        assert_eq!(normalize_base_href("/"), "/");
        assert_eq!(normalize_base_href("portal"), "/portal/");
        assert_eq!(normalize_base_href("/portal/"), "/portal/");

        let root = index_html("/").unwrap();
        assert!(root.contains(r#"<base href="/" />"#));
        let sub = index_html("/portal").unwrap();
        assert!(sub.contains(r#"<base href="/portal/" />"#));
    }

    #[tokio::test]
    async fn serves_spa_fallback_and_rejects_missing_assets() {
        let resp = serve(Method::GET, "/catalog".parse().unwrap(), HeaderMap::new());
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(resp.headers()[header::CACHE_CONTROL], "no-cache");
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        assert!(
            std::str::from_utf8(&body)
                .unwrap()
                .contains("<!doctype html>")
        );

        let missing = serve(
            Method::GET,
            "/assets/does-not-exist.js".parse().unwrap(),
            HeaderMap::new(),
        );
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);

        let well_known = serve(
            Method::GET,
            "/.well-known/missing".parse().unwrap(),
            HeaderMap::new(),
        );
        assert_eq!(well_known.status(), StatusCode::NOT_FOUND);

        let post = serve(Method::POST, "/".parse().unwrap(), HeaderMap::new());
        assert_eq!(post.status(), StatusCode::METHOD_NOT_ALLOWED);
    }

    #[tokio::test]
    async fn serves_under_subpath_with_rewritten_base() {
        let resp = serve_under(
            "/portal",
            Method::GET,
            "/portal/catalog".parse().unwrap(),
            HeaderMap::new(),
        );
        assert_eq!(resp.status(), StatusCode::OK);
        let body = resp.into_body().collect().await.unwrap().to_bytes();
        assert!(
            std::str::from_utf8(&body)
                .unwrap()
                .contains(r#"<base href="/portal/" />"#)
        );

        let locale = serve_under(
            "/portal",
            Method::GET,
            "/portal/locales/nl.json".parse().unwrap(),
            HeaderMap::new(),
        );
        assert_eq!(locale.status(), StatusCode::OK);
    }
}
