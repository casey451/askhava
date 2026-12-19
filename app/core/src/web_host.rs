//! The host of a special-scheme URL (`http`, `https`) as the WHATWG URL standard reads it, the
//! reading of the HTTP client's own parser (SEC-032, D-690, Hermes L-2649): tabs and newlines
//! removed, any run of `/` or `\` after `://` skipped, the authority ending at `/`, `\`, `?` or
//! `#`, user info dropped, the port cut at the first `:` outside brackets, the host
//! percent-decoded and folded (NFKC, lower case, the full stops of other scripts read as `.`),
//! and a host ending in a number read as an IPv4 address in decimal, octal (`0` lead) or hex
//! (`0x` lead) parts, one to four of them. `tests::url_host` holds the reading to the client's.

use std::net::{Ipv4Addr, Ipv6Addr};

use unicode_normalization::UnicodeNormalization;

/// A parsed host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WebHost {
    /// A domain, folded, possibly ending in `.`.
    Domain(String),
    /// An IPv4 address in any of its spellings.
    V4(Ipv4Addr),
    /// A bracketed IPv6 address.
    V6(Ipv6Addr),
}

impl WebHost {
    /// `localhost` or a subdomain of it, or a loopback, unspecified or IPv4-mapped loopback or
    /// unspecified address (SEC-032).
    pub(crate) fn is_local(&self) -> bool {
        match self {
            Self::Domain(d) => {
                let d = d.trim_end_matches('.');
                d == "localhost" || d.ends_with(".localhost")
            }
            Self::V4(ip) => ip.is_loopback() || ip.is_unspecified(),
            Self::V6(ip) => {
                ip.is_loopback()
                    || ip.is_unspecified()
                    || ip
                        .to_ipv4_mapped()
                        .is_some_and(|v4| v4.is_loopback() || v4.is_unspecified())
            }
        }
    }
}

/// The host of `rest`, the text after a special scheme's `://`; `None` where the standard
/// refuses the URL or reads an empty host.
pub(crate) fn web_host(rest: &str) -> Option<WebHost> {
    let rest: String = rest
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let rest = rest.trim_start_matches(['/', '\\']);
    let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    let host_port = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    if let Some(bracketed) = host_port.strip_prefix('[') {
        let inner = bracketed.split(']').next()?;
        return inner.parse().ok().map(WebHost::V6);
    }
    let raw = host_port.split(':').next().unwrap_or_default();
    let folded = fold(&percent_decoded(raw));
    if folded.is_empty() {
        return None;
    }
    if ends_in_number(&folded) {
        return ipv4(&folded).map(WebHost::V4);
    }
    Some(WebHost::Domain(folded))
}

/// `%XX` escapes decoded as UTF-8 (a broken sequence becomes U+FFFD).
fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], hex) {
            (b'%', Some(b)) => {
                out.push(b);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// NFKC, lower case, and the ideographic and halfwidth full stops read as `.`, as the
/// standard's domain-to-ASCII step maps them.
fn fold(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{3002}' | '\u{ff61}' => '.',
            other => other,
        })
        .nfkc()
        .flat_map(char::to_lowercase)
        .collect()
}

/// The standard's "ends in a number": the last label (a trailing empty one dropped) is all
/// digits or a whole IPv4 number.
fn ends_in_number(host: &str) -> bool {
    let mut parts: Vec<&str> = host.split('.').collect();
    if parts.last() == Some(&"") {
        if parts.len() == 1 {
            return false;
        }
        parts.pop();
    }
    let last = parts.last().copied().unwrap_or_default();
    (!last.is_empty() && last.bytes().all(|b| b.is_ascii_digit())) || number(last).is_some()
}

/// One IPv4 part: `0x` hex, a `0`-led octal or decimal; an empty `0x` is 0.
fn number(part: &str) -> Option<u64> {
    if part.is_empty() {
        return None;
    }
    let (digits, radix) = if let Some(hex) = part.strip_prefix("0x").or(part.strip_prefix("0X")) {
        (hex, 16)
    } else if part.len() > 1 && part.starts_with('0') {
        (&part[1..], 8)
    } else {
        (part, 10)
    };
    if digits.is_empty() {
        return Some(0);
    }
    if !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    Some(u64::from_str_radix(digits, radix).unwrap_or(u64::MAX))
}

/// The standard's IPv4 parser: one to four parts, every part but the last under 256, the last
/// filling the bytes left.
fn ipv4(host: &str) -> Option<Ipv4Addr> {
    let mut parts: Vec<&str> = host.split('.').collect();
    if parts.len() > 1 && parts.last() == Some(&"") {
        parts.pop();
    }
    if parts.len() > 4 {
        return None;
    }
    let numbers: Vec<u64> = parts.iter().map(|p| number(p)).collect::<Option<_>>()?;
    let (last, head) = numbers.split_last()?;
    if head.iter().any(|n| *n > 255) || *last >= 256u64.pow(5 - u32::try_from(numbers.len()).ok()?)
    {
        return None;
    }
    let mut value = *last;
    for (i, n) in head.iter().enumerate() {
        value += n * 256u64.pow(3 - u32::try_from(i).ok()?);
    }
    u32::try_from(value).ok().map(Ipv4Addr::from)
}
