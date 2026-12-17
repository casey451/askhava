# Laftly Rust review checkpoint

## Provenance

VERIFIED CHECKOUT (2026-12-04, supersedes the archive): public repo
`https://github.com/casey451/askhava`, branch `main`, commit
`1c375262fbd7b208f04434b76581433ed9f0aeb2` (2026-12-04 16:42 UTC, PR #1799).
Local read-only clone: `/home/casey/Work/laftly-checkout` (single branch, file
permissions read-only; do not chmod, fetch, pull or build inside it). 5,228
tracked files, 1,187 of them `.rs`; top-level dirs include app, kit, tests,
migrations, runner, twin, scripts, .github. The inventory below describes the
old preview archive and must be re-measured from this checkout.

Superseded: preview archive `/home/casey/Downloads/LAFTLY-LOCAL-PREVIEW-PART-1.zip`
(no Git metadata, unknown revision).

## Verified inventory

- 598 Rust files.
- Workspace members: app/*, tests/integration, tests/security, tests/recovery, tests/fixtures.
- Cargo lockfiles in archive: 0.
- Cargo CI definition at `.github/workflows/ci.yml`.

- `askhava-adapters` at `app/adapters/Cargo.toml`
- `askhava-businesses` at `app/businesses/Cargo.toml`
- `askhava-catalog` at `app/catalog/Cargo.toml`
- `askhava-core` at `app/core/Cargo.toml`
- `askhava-messaging` at `app/messaging/Cargo.toml`
- `askhava-payments` at `app/payments/Cargo.toml`
- `askhava-privacy` at `app/privacy/Cargo.toml`
- `askhava-quotes` at `app/quotes/Cargo.toml`
- `askhava-integration` at `tests/integration/Cargo.toml`
- `askhava-recovery-tests` at `tests/recovery/Cargo.toml`

## Pre-production review

1. Pin the branch and commit in the checkpoint. Read repository instructions,
   release configuration, Cargo manifests and lockfile, and CI workflows to
   identify the crates, features, and entry points that ship.
2. Review the externally facing adapters and authorization and data boundaries
   first. Then cover correctness, error handling, recovery, release and
   dependency checks, and architecture and operational risks. Use one bounded
   subsystem per review phase and record coverage and gaps on disk.
3. Have Hermes surface candidates from local source and checks. Ask ChatGPT
   and DeepSeek independently to challenge substantive claims and suggest fixes
   using public facts or synthetic briefs under the consultation policy.
4. Report findings by production impact with commit and file references, an
   evidence receipt, and a proposed fix or next check. Keep unsupported leads
   open. Keep repository contents and raw evidence local.

## Coverage and handoff

Use `python -B ~/Work/hermes-review/rust/review_coverage.py init CHECKOUT LEDGER`
to pin the local Git tree. The ledger is a private JSON file stored outside
the checkout. Use `groups LEDGER` for the initial crate and subsystem map.
Use `next LEDGER --group GROUP` to select a bounded packet
from the crate or subsystem under review. The default packet covers at most
12 files and targets 24,000 source bytes. Files larger than a packet are
marked for sliced reads. A packet's byte size is an input estimate.

Read the pinned blobs by commit and path. Record each covered file with
`record LEDGER reviewed PATH --receipt FILE --reason TEXT`. Use `partial`
when only a section was reviewed and `excluded` for a scoped exclusion.
Keep these entries visible with their supporting receipt and reason. Use
`status LEDGER` to report reviewed, partial, excluded, unavailable, and
pending counts. Revisit caller and dependency boundaries after the per-crate
passes. Keep the command output in the project checkpoint.

For a Claude handoff, keep a structured citation index with the report.
Use a JSON object with a `commit` and a `findings` array. Each entry has
`id`, `path`, `line`, and the full verbatim source line in `quote`.
Run `verify-citations LEDGER FINDINGS_JSON` to check the references against
the commit. Then review each claim against its surrounding context and attach
the proposed remediation and verification criteria. Report coverage gaps
with the handoff.

Measure accuracy against the same held-out Rust review cases run by a stronger
baseline model under comparable access and tooling. Score missed serious
findings, false positives, evidence quality, and fix verification. Include
clean controls and at least one multi-session task. Record time separately.

The [independent readiness grade](capability-trial/readiness-pilot/independent-grade.md)
records the multi-crate coverage and report trial and the separate 40-case
confirmation results. The pilot supports a bounded Laftly review with
independent checking when the current source becomes available.
