//! A link as a browser and the guarded fetch read it (BIZ-052, D-3037, Hermes L-2813): parsed by
//! the HTTP client's WHATWG parser, so dot segments, `%2e` and backslashes are resolved and the
//! host is folded before any check looks at it.

/// A parsed link: its normal form, host and the path, query and fragment after the host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebLink {
    href: String,
    host: String,
    rest: String,
    plain_https: bool,
}

impl WebLink {
    /// `text` as the browser reads it; `None` where no browser reads a link with a host.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let url = reqwest::Url::parse(text).ok()?;
        let host = url.host_str()?.to_owned();
        let mut rest = url.path().to_owned();
        if let Some(query) = url.query() {
            rest = format!("{rest}?{query}");
        }
        if let Some(fragment) = url.fragment() {
            rest = format!("{rest}#{fragment}");
        }
        let plain_https = url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.port().is_none();
        Some(Self {
            href: url.into(),
            host,
            rest,
            plain_https,
        })
    }

    /// The link in its normal form, the one the browser opens.
    #[must_use]
    pub fn href(&self) -> &str {
        &self.href
    }

    /// The host, lower-cased (an IPv6 host keeps its brackets).
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    /// The resolved path with its query and fragment, as the browser sends and shows them.
    #[must_use]
    pub fn rest(&self) -> &str {
        &self.rest
    }

    /// `https`, with no user name, password or port.
    #[must_use]
    pub const fn is_plain_https(&self) -> bool {
        self.plain_https
    }
}
