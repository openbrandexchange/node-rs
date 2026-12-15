//! Host-based portal routing and canonical portal URL helpers for multi-tenant
//! Open Brand Exchange installations (`https://<slug>.<base-domain>` and
//! custom brand domains).

/// Reserved single-level subdomain labels that a multi-tenant OBX hoster must
/// never assign to a tenant portal (platform services, authentication, mail,
/// billing, and common phishing lookalikes).
///
/// Kept strictly sorted in ASCII order so `binary_search` works in O(log n).
pub const RESERVED_SUBDOMAINS: &[&str] = &[
    "aanmelden",
    "about",
    "account",
    "accounts",
    "admin",
    "api",
    "app",
    "assets",
    "auth",
    "beta",
    "billing",
    "blog",
    "cdn",
    "checkout",
    "console",
    "dashboard",
    "demo",
    "dev",
    "docs",
    "download",
    "downloads",
    "email",
    "facturen",
    "files",
    "ftp",
    "help",
    "imap",
    "inloggen",
    "internal",
    "invoice",
    "invoices",
    "login",
    "mail",
    "manage",
    "media",
    "mta-sts",
    "mx",
    "ns1",
    "ns2",
    "oauth",
    "obx",
    "partner",
    "partners",
    "password",
    "pay",
    "payment",
    "payments",
    "pop",
    "portal",
    "preview",
    "reset",
    "root",
    "secure",
    "security",
    "settings",
    "signin",
    "signup",
    "smtp",
    "sso",
    "staging",
    "static",
    "status",
    "support",
    "test",
    "upload",
    "uploads",
    "verify",
    "webhook",
    "webhooks",
    "webmail",
    "www",
];

/// Returns `true` when `label` is a syntactically valid single DNS label for a
/// portal subdomain (lowercase ASCII letters, digits, hyphens; 2..=63 chars;
/// no leading or trailing hyphen).
pub fn is_valid_subdomain_label(label: &str) -> bool {
    let bytes = label.as_bytes();
    if !(2..=63).contains(&bytes.len()) {
        return false;
    }
    if bytes[0] == b'-' || bytes[bytes.len() - 1] == b'-' {
        return false;
    }
    bytes
        .iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// Returns `true` when `label` is reserved for platform use (case-insensitive).
pub fn is_reserved_subdomain(label: &str) -> bool {
    let lower = label.trim().to_ascii_lowercase();
    RESERVED_SUBDOMAINS.binary_search(&lower.as_str()).is_ok()
}

/// Strips an optional `:port` and trailing dot from an HTTP `Host` header value
/// and lowercases it.
pub fn normalize_host(host: &str) -> String {
    let h = host.trim();
    let without_port = match h.rsplit_once(':') {
        Some((left, port)) if !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()) => left,
        _ => h,
    };
    without_port.trim_end_matches('.').to_ascii_lowercase()
}

/// Extracts a single-level tenant subdomain from `host` under `base_domain`
/// (for example `extract_subdomain("maison-noor.example.com", "example.com")`
/// returns `Some("maison-noor")`). Returns `None` for the apex domain,
/// multi-level subdomains, invalid labels, or reserved names.
pub fn extract_subdomain(host: &str, base_domain: &str) -> Option<String> {
    let host_norm = normalize_host(host);
    let base_norm = normalize_host(base_domain);
    if base_norm.is_empty() {
        return None;
    }
    let suffix = format!(".{base_norm}");
    let prefix = host_norm.strip_suffix(&suffix)?;
    if prefix.contains('.') {
        return None;
    }
    if !is_valid_subdomain_label(prefix) || is_reserved_subdomain(prefix) {
        return None;
    }
    Some(prefix.to_string())
}

/// Builds the canonical base URL (without trailing slash) for portal links such
/// as invitations, password resets, and access requests:
///
/// 1. Verified active `custom_domain` → `https://<custom_domain>`
/// 2. Valid, non-reserved `slug` under `base_domain` → `https://<slug>.<base_domain>`
/// 3. Otherwise → `fallback_origin` (trimmed of trailing `/`)
pub fn portal_base_url(
    custom_domain: Option<&str>,
    slug: Option<&str>,
    base_domain: Option<&str>,
    fallback_origin: &str,
) -> String {
    if let Some(domain) = custom_domain.map(normalize_host).filter(|d| !d.is_empty()) {
        return format!("https://{domain}");
    }
    if let (Some(s), Some(base)) = (
        slug.map(|v| v.trim().to_ascii_lowercase()),
        base_domain.map(normalize_host).filter(|b| !b.is_empty()),
    ) {
        if is_valid_subdomain_label(&s) && !is_reserved_subdomain(&s) {
            return format!("https://{s}.{base}");
        }
    }
    fallback_origin.trim_end_matches('/').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reserved_list_is_sorted_unique_and_valid() {
        for pair in RESERVED_SUBDOMAINS.windows(2) {
            assert!(
                pair[0] < pair[1],
                "RESERVED_SUBDOMAINS not strictly sorted: {} >= {}",
                pair[0],
                pair[1]
            );
        }
        for label in RESERVED_SUBDOMAINS {
            assert!(is_valid_subdomain_label(label), "invalid label: {label}");
        }
        assert!(is_reserved_subdomain("app"));
        assert!(is_reserved_subdomain("LOGIN"));
        assert!(is_reserved_subdomain("mta-sts"));
        assert!(!is_reserved_subdomain("maison-noor"));
    }

    #[test]
    fn extracts_single_level_non_reserved_subdomains() {
        assert_eq!(
            extract_subdomain("Maison-Noor.example.com:443", "example.com").as_deref(),
            Some("maison-noor")
        );
        assert_eq!(extract_subdomain("example.com", "example.com"), None);
        assert_eq!(extract_subdomain("app.example.com", "example.com"), None);
        assert_eq!(extract_subdomain("a.b.example.com", "example.com"), None);
        assert_eq!(extract_subdomain("-bad.example.com", "example.com"), None);
    }

    #[test]
    fn canonical_portal_base_url_prefers_custom_domain_then_subdomain_then_fallback() {
        assert_eq!(
            portal_base_url(
                Some("portal.maison-noor.example"),
                Some("maison-noor"),
                Some("hoster.example"),
                "https://app.hoster.example"
            ),
            "https://portal.maison-noor.example"
        );
        assert_eq!(
            portal_base_url(
                None,
                Some("maison-noor"),
                Some("hoster.example"),
                "https://app.hoster.example"
            ),
            "https://maison-noor.hoster.example"
        );
        assert_eq!(
            portal_base_url(
                None,
                Some("login"),
                Some("hoster.example"),
                "https://app.hoster.example/"
            ),
            "https://app.hoster.example"
        );
        assert_eq!(
            portal_base_url(None, Some("maison-noor"), None, "http://127.0.0.1:8080/"),
            "http://127.0.0.1:8080"
        );
    }
}
