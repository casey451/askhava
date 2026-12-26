# Local Laftly source review

## Scope and provenance

This is a human-checked review of one file from the local preview archive: `repo/app/adapters/src/base.rs`, lines 430–710. The archive SHA-256 is `f36dd9fdd596d5e3a20a285d737c48b5ac09e76958a1816aeb45228a9f7fc87e`. Its repository revision is unknown, so these observations do not establish anything about the current GitHub repository.

## Result

No confirmed security vulnerability was established in this bounded review. The implementation has several relevant safeguards: hostname allowlisting, per-hop DNS resolution pinned into the HTTP client, validation of each redirect by the next `fetch_hop`, an outer timeout around the complete redirect chain, and a content-length check plus incremental body-size check.

The Hermes-generated report incorrectly claimed that timeouts could accumulate across redirects. `fetch_untrusted` wraps the full `follow_hops` future in `tokio::time::timeout(policy.timeout)` (lines 564–569), so the total operation has the stated outer deadline. The per-DNS and HTTP client timeouts do not make that outer deadline longer.

The generated report also described the `strip_suffix` hostname check as brittle. The condition requires the remaining prefix to end in a dot (lines 509–514), which implements the expected exact-host-or-subdomain boundary. For example, `attacker.example.com` can match `example.com`, while `example.com.attacker.net` cannot.

## Follow-up question, not a confirmed finding

`read_capped` rejects a chunk after `response.chunk().await` returns it (lines 627–636). This prevents the returned `Vec` from accumulating beyond `max_bytes`, including when `Content-Length` is absent. It does not, by itself, prove that peak transient memory is bounded to `max_bytes`: one transport chunk may already have been buffered before its size is checked. Whether that matters depends on the HTTP stack's frame/chunk bounds and deployment conditions, which were not established from this file. If strict peak-memory bounds are required, test chunked responses with oversized frames using the pinned dependency versions and consider a lower-level bounded stream read.

## Limits

This was a source-only review of one file, not a live-system test, dependency audit, or review of the current GitHub checkout. No exploitability claim is made. Hermes initially produced false-positive claims; correcting those required human source validation. Keep that as the review result when evaluating the assistant.
