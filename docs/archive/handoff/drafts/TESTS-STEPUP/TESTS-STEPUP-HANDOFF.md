# TESTS-STEPUP — tests-first handoff

Snapshot: supplied `main` ec3a284. Static review only; no external sources or production edits. 22 tests: **20 predicted green, 2 predicted red under proposed policy**. These are predictions, not measured PostgreSQL results.

## Verdict

The observed member-level checks exist, but the claimed route bypass is not present for requests and removal. Confirmation is separately and deliberately exempted by D-5298. A valid emailed code is required; possession of session B and A's fresh Verify alone cannot confirm an address without the separate emailed code. Notice confirmation has the same explicit exemption, so it receives an additional policy vector.

### Exact source trace

All paths below are relative to `repo/` in the supplied archive.

- Composition: `app/server/src/lib.rs:574–576` merges real step-up and address routes; `:748–773` assembles the router. `app/portals/src/address_changes.rs:28–35` declares the three address paths; `app/server/src/address_changes.rs:158–171` wires the POST handlers.
- Real Verify: `app/server/src/business_step_up.rs:83–86` mounts the send/check paths, `:254–257` dispatches send, `:268–280` resolves the signed-in principal and checks the code. `app/portals/src/step_up_page.rs:411–442` checks the live challenge and successful Verify; `:475–492` consumes the record and commits `record_session_step_up` with the session ID. `app/businesses/src/email_verification.rs:237–251` stores timestamp and session atomically. `app/portals/src/business_auth.rs:309–335` resolves the cookie to a distinct session ID.
- Notice request: `app/server/src/address_changes.rs:375–403` resolves principal and dispatches `request_address_change`, `:404–418` only sends the code after success. `app/portals/src/address_changes.rs:144–159` checks `require_step_up` **before** minting mailbox or calling `request_notice_change`. The API alias is `app/businesses/src/api.rs:91–94`; `app/businesses/src/email_verification.rs:384–403` invokes `may_change`, which reads member timestamp only at `:318–338`. That check is a backstop, not the portal's first gate.
- Backup request: same route and handler; `app/portals/src/address_changes.rs:151–163` gates before `request_backup`. `app/businesses/src/backup_address.rs:154–162` calls `checked`; `:90–105` calls `allowed`; `:67–87` is the member-only backstop. B never reaches it when A is the fresh session.
- Backup removal: `app/server/src/address_changes.rs:465–486` calls `remove_backup_address`; `app/portals/src/address_changes.rs:203–217` calls `require_step_up` before membership checks and `remove_backup`; `app/businesses/src/backup_address.rs:280–301` checks `checked` before removal and notification. B cannot reach the mutation.
- Shared freshness: `app/portals/src/business_portal.rs:118–143` calls `has_fresh_step_up` with the acting principal's member/business/session and returns `NeedsCode` otherwise. `app/businesses/src/api.rs:187–214` requires matching `step_up_session = $3` and a nonfuture time within `STEP_UP_LIFE`; `app/businesses/src/email_verification.rs:34` defines five minutes. `app/server/src/address_changes.rs:238–244` maps `NeedsCode` to 303 to `/b/step-up?return=%2Fb%2Faddresses`.
- Backup confirmation: `app/server/src/address_changes.rs:423–459` resolves the principal, parses typed address/code, applies limits and invokes `confirm_address_change`. `app/portals/src/address_changes.rs:175–194` checks `may_act` only, not `require_step_up`, then invokes `confirm_backup` at line 189. `:220–226` allows owner or self. `app/businesses/src/backup_address.rs:237–272` checks current member, pending row, lifetime, attempts and exact emailed code; `:267–271` verifies, logs and queues the notice. **Neither `checked` nor `allowed` is called.** B with the valid emailed code succeeds even without any fresh Verify in B.
- Notice confirmation: same handler; `app/portals/src/address_changes.rs:182–187` checks `may_act`, mints the typed mailbox and calls `confirm_mailbox`. `app/businesses/src/email_verification.rs:448–494` validates the code and calls `moved`; `:531–569` updates the member's mailbox and queues/logs the change. No fresh step-up gate here either.
- Legacy row: `app/businesses/src/email_verification.rs:217–229` clears `step_up_session` on `record_step_up`; `app/businesses/src/api.rs:202–214` rejects NULL for any actual session. Tests pin this using `step_up_record` and real request/removal routes.

## Specification ruling needed

- `docs/decisions.md:2746` (D-5314): explicitly keeps the two lower-level readers per member as backstops, because production callers pass `require_step_up` first. Session-less legacy calls exist for DONE businesses-level tests. No change to these readers is needed to fix the three already protected routes. Adding a session argument to businesses functions changes the deliberate layering/API design.
- `docs/decisions.md:2897` (D-5665) defines NULL session rows, no FK and session record API; `:3167` (D-6246) logs a follow-up not yet planned, not a reproduction of these route bypasses. `:3173` (D-6255) confirms newest-session-wins.
- **`docs/decisions.md:2794` (D-5298): "The code form needs no new step-up: the emailed code is the proof."** This directly authorizes current confirmation behavior. `docs/decisions.md:2795` (D-5299) describes notification on confirmation. `docs/spec/security.md:42` (SEC-038) still says fresh Verify within five minutes and does not yet contain D-5314's planned same-session wording. `docs/spec/security.md:28` (SEC-024), `docs/spec/businesses.md:44` (BIZ-040), and `:47` (BIZ-043) govern signed-in actor, verification and notification. Decide whether the emailed code is sufficient or confirmation itself requires current-session Verify. If stricter, explicitly supersede D-5298, clarify SEC-038 and update both confirmation branches; do not mislabel the two policy tests as already-authorized regressions.

## Vector table

All routes are POST. Where required, setup also drives the real Verify send/check endpoints and real emailed-link sign-in. Expected on unmodified main:

| Test function | Vector | Route driven | Expected | Notes |
|---|---|---|---|---|
| `other_session_notice_request_refused` | notice action in B after A Verify | `/b/addresses/request` | GREEN | Session mismatch; no mutation or mail |
| `same_session_notice_request_succeeds` | notice action in A after A Verify | `/b/addresses/request` | GREEN | Real positive control |
| `no_verify_notice_request_refused` | notice request with neither session verified | `/b/addresses/request` | GREEN | Freshness missing |
| `expired_notice_request_refused` | notice action with record 6 minutes old | `/b/addresses/request` | GREEN | Backdated with public record API |
| `legacy_notice_request_refused` | notice action with fresh time and NULL session | `/b/addresses/request` | GREEN | Legacy record cannot unlock portal |
| `policy_other_session_notice_confirm_refused` | Valid notice email code in B after A requests | `/b/addresses/confirm` | RED (proposed policy) | D-5298 policy change; B mutates on main |
| `same_session_notice_confirm_succeeds` | notice action in A after A Verify | `/b/addresses/confirm` | GREEN | Real positive control |
| `other_session_backup_request_refused` | backup action in B after A Verify | `/b/addresses/request` | GREEN | Session mismatch; no mutation or mail |
| `same_session_backup_request_succeeds` | backup action in A after A Verify | `/b/addresses/request` | GREEN | Real positive control |
| `no_verify_backup_request_refused` | backup request with neither session verified | `/b/addresses/request` | GREEN | Freshness missing |
| `expired_backup_request_refused` | backup action with record 6 minutes old | `/b/addresses/request` | GREEN | Backdated with public record API |
| `legacy_backup_request_refused` | backup action with fresh time and NULL session | `/b/addresses/request` | GREEN | Legacy record cannot unlock portal |
| `policy_other_session_backup_confirm_refused` | Valid backup email code in B after A requests | `/b/addresses/confirm` | RED (proposed policy) | D-5298 policy change; B mutates on main |
| `same_session_backup_confirm_succeeds` | backup action in A after A Verify | `/b/addresses/confirm` | GREEN | Real positive control |
| `other_session_backup_remove_refused` | backup action in B after A Verify | `/b/addresses/remove-backup` | GREEN | Session mismatch; no mutation or mail |
| `same_session_backup_remove_succeeds` | backup action in A after A Verify | `/b/addresses/remove-backup` | GREEN | Real positive control |
| `expired_backup_remove_refused` | backup action with record 6 minutes old | `/b/addresses/remove-backup` | GREEN | Backdated with public record API |
| `legacy_backup_remove_refused` | backup action with fresh time and NULL session | `/b/addresses/remove-backup` | GREEN | Legacy record cannot unlock portal |
| `owner_other_member_notice_request_refused` | Owner acting for another member: notice request | `/b/addresses/request` | GREEN | Target freshness/other owner session insufficient |
| `owner_other_member_notice_request_succeeds` | Owner acting for another member: notice request | `/b/addresses/request` | GREEN | Fresh acting owner can request |
| `owner_other_member_backup_request_refused` | Owner acting for another member: backup request | `/b/addresses/request` | GREEN | Target freshness/other owner session insufficient |
| `owner_other_member_backup_request_succeeds` | Owner acting for another member: backup request | `/b/addresses/request` | GREEN | Fresh acting owner can request |

## Handoff / verification

Copy `app/server/tests/step_up_session_notice_backup.rs` into the matching repository path. Do not automatically integrate the two `policy_` tests as release-blocking regressions unless the D-5298 change is approved. Run:

```sh
rustfmt --edition 2024 app/server/tests/step_up_session_notice_backup.rs
SQLX_OFFLINE=true cargo test -p askhava-server --test step_up_session_notice_backup -- --skip policy_
SQLX_OFFLINE=true cargo test -p askhava-server --test step_up_session_notice_backup policy_
```

Use the project's normal migrated PostgreSQL test environment (`DATABASE_URL`, roles, migrations) and pinned Rust/SQLx tooling. No Rust compiler, Cargo or rustfmt is installed in this review container; compilation, formatting via rustfmt, clippy and database execution are **not verified**. Whitespace, function names, exported APIs and route wiring were statically checked. No sleeps, direct cross-module SQL, ignored tests, or changes to non-test sources. Expiry uses the existing public timestamp-seeding approach from `app/server/tests/address_changes_route.rs:279–287`, with actual Verify before backdating.

The tests check the actual 303 Location, no-store, fake provider sends, card notice destinations, mutation audit actions, absence of newly minted mailbox via public `mailboxes_of`, and both notification task kinds in a single claim. They set up an actual verified backup before removal; confirmation uses the exact captured email code and a still-live pending request. The policy vector retries the same code in A after a successful refusal to prove it was not consumed. Exact raw pending-row equality is blocked by TD-SEC-10 and lack of a public read-only pending row inspection API (D-5302, `docs/decisions.md:2798`); the limitation is marked in source. Rate-limit and authorization-refusal records may legitimately change and are excluded from the mutation audit comparison. No assertion reports plaintext contact data.
