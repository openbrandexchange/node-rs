//! The bundled admin-ui (provided by the shared Apache-2.0 `obx-portal-ui`
//! crate): the brand admin and the retailer portal, a single-page app.

use axum::http::{HeaderMap, Method, Uri};
use axum::response::{IntoResponse, Response};

use crate::problem::Problem;

/// A file of the bundled admin-ui build (for example `locales/nl.json`).
pub fn dist_file(name: &str) -> Option<std::borrow::Cow<'static, [u8]>> {
    obx_portal_ui::dist_file(name)
}

pub async fn serve(method: Method, uri: Uri, headers: HeaderMap) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return Problem::new("method_not_allowed", "Only GET is supported here.").into_response();
    }
    obx_portal_ui::serve(method, uri, headers)
}
