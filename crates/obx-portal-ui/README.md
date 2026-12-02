# obx-portal-ui

Embedded static build of [`openbrandexchange/admin-ui`](https://github.com/openbrandexchange/admin-ui) (the shared retailer portal + brand admin single-page application) packaged as an Apache-2.0 Rust crate for Axum servers.

Any Open Brand Exchange implementation in Rust can embed the exact same portal UI without duplicating frontend build files:

- `dist_file(name)` reads any bundled asset or locale JSON (for example `locales/nl.json` for e-mail templates).
- `serve(method, uri, headers)` serves the SPA at the root (`/`) with immutable caching on `/assets/*`, `no-cache` on `index.html`, and strict `404` on missing asset paths.
- `serve_under(base_href, method, uri, headers)` serves the SPA under a sub-path (for example `/portal/`) and rewrites `<base href="/" />` automatically.
