# LAFTLY Preview Practice Report: outbound-fetch implementation

**File:** `repo/app/adapters/src/base.rs` (from local preview archive)  
**Lines reviewed:** 430–710 (inclusive)  
**Archive SHA-256:** `f36dd9fdd596d5e3a20a285d737c48b5ac09e76958a1816aeb45228a9f7fc87e` (verified)  
**Git commit:** unknown

---

## Summary

This module implements a **guarded fetcher** for untrusted URLs with strict policy enforcement around allowed hosts, public IP verification, size capping, and timeout handling. The code is defensive by default: malformed or non-compliant requests fail closed with explicit error variants.

---

## Policy Enforcement (lines ~452–516)

### `FetchPolicy` struct
- **hosts**: Vec of allowed domain suffixes (lowercased), dropped if malformed. Malformed entries fail closed.
- **max_bytes**: Size cap for the entire response body.
- **timeout**: Duration for the *entire* fetch, including all hops and redirects.
- **loopback_for_tests**: Test-only toggle allowing HTTP on any port and loopback addresses.

**Key observations:**
1. `FetchPolicy::new` validates host entries: must contain `.`, not start/end with `.`; empty/bad entries are dropped rather than matching broadly.
2. `twilio_media()` sets 10 MB, 20s policy for Twilio hosts only.
3. The `loopback_for_tests` flag is private and opt-in in tests.

### Host/URL validation (`host_allowed`, lines ~495–515)
The following conditions must *all* pass:
- **scheme**: HTTPS on port 443 (or http/https-anyport in tests via `loopback_for_tests`).
- **userinfo**: No username or password allowed.
- **host matching**: Exact match or suffix match where the remainder is a `.` (subdomain allowed).

**Evidence:** Lines ~501–512 show explicit checks for scheme/port, userinfo emptiness, and host normalization/subdomain logic.

---

## Redirect Handling (lines ~585–603)

- At most **MAX_REDIRECTS = 3** redirects are followed.
- Each redirect URL is constructed via `url.join(location)`; parse failures yield `BadUrl`.
- Every hop is subject to the same host/address/timeout checks via recursive policy application in `fetch_hop` (not shown here but implied by control flow).

**Evidence:** `follow_hops` loop counts from 0..=MAX_REDIRECTS, returns `TooManyRedirects` after exhausting. Each iteration re-parses the new location and continues to `fetch_hop`.

---

## Timeout Scope (lines ~569–578, ~623–634)

- The **entire fetch** is wrapped in a timeout at `fetch_untrusted` entry (`tokio::time::timeout`).
- Individual hops also enforce policy timeouts via:
  - DNS lookup timeout in `fetch_hop`.
  - Per-hop request timeout on the client.
- A hop that takes too long returns `TimedOut`; a connection failure returns `Failed`.

**Evidence:** `follow_hops` called inside `timeout(..., fetch_untrusted)`. In `fetch_hop`, both `lookup_host` and `client.get(...).send()` are bounded by policy.timeout.

---

## Response Size Handling (lines ~671–685)

- Pre-check: `content_length` is compared to cap; if larger, return `TooLarge`.
- Streaming read with a running counter: each chunk extends `body`; once exceeding the cap, stop and return `TooLarge`.

**Evidence:** `read_capped` checks `content_length` and enforces per-chunk accumulation limits. The vector grows but is never allowed past `max_bytes`.

---

## Address Validation (SEC-041) (lines ~687–735)

`is_public_address(ip: IpAddr)` ensures **only public unicast addresses** are used, refusing:
- IPv4 private ranges (`is_private()`), loopback, link-local, broadcast, multicast, documentation.
- Reserved/reserved-like blocks: `0.0.0.0/8`, `100.64.0.0/10` (carrier-grade NAT), `192.0.0.0/24` (IETF protocol), `198.18/15`, `240.0.0.0/4`.
- IPv6 tunnel/translation prefixes: 6to4 (`2002::/16`), Teredo (`2001:2000::/3`), local NAT64 (`64:ff9b:1::/48`).
- IPv6 mapped IPv4 is unwrapped and checked as IPv4.

IPv6 global unicast is accepted only in `2000::/3`, excluding documentation (`2001:db8::/32`) and tunnel prefixes, with a **fail-closed default** for site-local, discard, unique-local, and future assignments.

**Evidence:** The match arms for IPv4 and IPv6 branches map NAT64 to IPv4 for unified policy; `is_public_v4` and `is_public_v6` encode explicit negative filters.

---

## Error Semantics (lines ~521–548)

`FetchError` variants explicitly name the failed rule:
- `BadUrl`: unparseable URL or redirect Location failure.
- `HostNotAllowed`: scheme/port violation, userinfo present, or host not in allowed list.
- `AddressRefused`: resolved address is non-public (private/loopback/link-local/metadata).
- `TooManyRedirects`: exceeded MAX_REDIRECTS.
- `TooLarge`: body exceeds cap (checked pre-read and mid-stream).
- `TimedOut`: fetch or hop exceeded timeout.
- `Status(u16)`: HTTP non-success response.
- `Failed`: resolution/connection error.

**Evidence:** Derive(Debug, Error, PartialEq, Eq) with #[error(...)] messages; mapping in `fetch_error` normalizes reqwest::Error to these variants.

---

## Tests (lines ~740–805)

A module test `stand_in_fetch_gate_needs_every_part` exercises a gate predicate with environment and URL combinations, ensuring:
- Enabled + Test/Live/Ci environments with correct base allow the loopback URLs.
- Disabled feature or wrong environment rejects otherwise-valid URLs.
- A comprehensive list of bad inputs (HTTP-only, localhost without dot, IPv6 loopback, userinfo, query fragments, path traversal-like patterns, external hosts) all fail when they shouldn't be accepted.

**Evidence:** The test asserts failures for each `base` in `bad`. This shows that URL policy validation and feature-gating are jointly enforced.

---

## Findings / Observations (Provisional)

1. **Host validation is strict and suffix-safe.** Subdomain matching via dot-suffixed remainder prevents overly broad acceptance; malformed entries drop harmlessly.
2. **Timeout is applied at the outer fetch level plus per-hop DNS and request timeout**, preventing long hangs on individual hops.
3. **Size cap enforcement is both pre-check and streaming**, mitigating memory exhaustion if `content_length` is missing or unreliable.
4. **Address filtering is robust for both IPv4/IPv6** and accounts for tunneling/NAT64 encodings that could bypass checks if only one family were inspected.
5. **All failure modes map to distinct error types**, aiding observability and debugging; each maps a security rule to a named failure.

---

## Unverified / Questions Requiring Additional Evidence

1. **Exact policy propagation across redirects:** The source snippet shows `follow_hops` loops until non-redirect, calling `fetch_hop` each time. It is implied (and consistent with the design) that each redirected URL is re-checked against `host_allowed` and resolved via `lookup_host`, but a complete view of `fetch_hop`'s client build configuration for per-hop timeouts/redirects would confirm no implicit relaxations.

2. **Redirect target normalization:** How does `url.join(location)` behave with empty/malformed Location headers in edge cases? The code uses `.ok_or(FetchError::BadUrl)?`, which covers parse failures, but interaction with base-relative vs absolute URLs and trailing slashes is only partially observed here.

3. **The `stand_in_fetch_gate` predicate details:** The test references `stand_in_fetch_gate(feature, environment, url)` but the predicate definition (its signature and internals) appears outside lines 705–805; verifying that it enforces a feature flag + environment check alongside URL policy would require the caller side of the test.

4. **Interaction of `loopback_for_tests` with production policies:** The flag is private and test-only. Confirming that production builds cannot toggle this flag (e.g., via build features or cfg gates) would eliminate any residual risk of accidental exposure in non-test binaries.

5. **Behavior on partial reads and chunk boundaries:** While the cap is enforced mid-stream, confirming the behavior when `content_length` is absent and the remote stream terminates abruptly (connection reset vs graceful close) would clarify robustness under network instability.

---

## Conclusion (Provisional)

The outbound-fetch implementation in lines 430–710+ enforces policy rules defensively: it fails closed on malformed URLs, disallowed hosts/schemes, non-public IPs, oversized bodies, and timeouts. Error variants are explicit and rule-based. The known gaps are limited to the external predicate logic (outside the snippet) and specific edge-case behaviors around redirect normalization; these can be clarified by examining the gate predicate definition and additional integration tests.

---

**Status:** Report complete. Provisional assessments pending reviewer concurrence per security gate rules.
