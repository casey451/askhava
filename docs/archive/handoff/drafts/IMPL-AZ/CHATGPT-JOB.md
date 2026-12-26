# ChatGPT job IMPL-AZ (T863): the pick code by email, one patch

## Background

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16) connects homeowners with local businesses. When a homeowner picks a business on the quote page, she confirms with a one-time code (Twilio Verify, behind an adapter).

Today the code goes by text (Verify SMS) or by a tapped voice call. T863 makes it follow the texting mode. When homeowner texting isn't available after the Gate C date, the code goes by Verify's email channel to her conversation address. With no address, she gets the call. If she's opted out, she gets email or nothing.

- The base is main `886cb9c`. `base/` holds every file this job needs, at that commit.
- T863's dependencies (T862: the conversation address in `privacy`; T854; T880) are already on main.

`base/kit/prompts/T863.md` is the task prompt: goal, acceptance, owned files and decisions. It wins over anything here, and so do the D-numbers it cites. Read it first, then:

- `base/docs/handoff/drafts/T863.md`: an earlier unrun plan draft. The prompt wins over it. Its "PLAN GAP" about a migration is resolved: the prompt now owns `migrations/0222_picks_code_email.sql`.
- `base/docs/handoff/drafts/TESTS-14/pick_code_by_email.rs.txt`: the task's test file, written ahead (3 pass, 2 fail on main: `run-results-on-main.txt`).
  - Copy it to `tests/integration/tests/pick_code_by_email.rs`, then check every assertion against the prompt.
  - Apply the prompt's D-6325 change to `td_pick_13_replaced_address_does_not_retarget_check` (line 322). It now expects refusal with zero Verify checks, then success after a resend to the new address.
  - Add TD-PICK-76 (her tapped call with texting off and no address: the pick completes with zero texts and zero emails) and the opted-out, no-address case, if the draft lacks them.

## What to build (summary; the prompt has the detail)

1. **Migration** `migrations/0222_picks_code_email.sql` (style: `base/migrations/0214_*`; the table is from `0079_picks_code.sql`, which must not be edited):
   - widen the attempt `channel` CHECK to `sms`, `call` and `email`;
   - add `dest_digest bytea` with `CHECK ((channel = 'email') = (dest_digest IS NOT NULL))`.
2. **picks:**
   - `insert_code` stores the channel and the digest, and `latest_code` returns them.
   - `check_code` and `check_email_code` take the secret. Inside the existing locked transaction they compare the channel recorded on the attempt, and for email the digest of her current conversation address. A mismatch is `NoCode`: no try counted, no Verify call.
   - The digest is HMAC-SHA256 over the `ID_SECRET` version, the label `picks.code_dest`, the attempt id (generated in Rust before the INSERT) and the lowercased address, each length-prefixed as `base/app/calls/src/pins.rs` `caller_digest` does.
   - `send_email_code` must record `email`, not the `sms` workaround it writes today.
   - `hmac` goes in `app/picks/Cargo.toml` as a workspace dependency (see the root `Cargo.toml`).
   - Read her address only through `privacy::api::read_conversation_for_pick_code` (`base/app/privacy/src/conversation_email.rs:257`). Never put the plaintext address in the picks DB, a cookie, a task payload or a log.
3. **portals `start_code`** (`pick_flow.rs:787–838`): route by `businesses::api::homeowner_texting_number`'s predicate (`base/app/businesses/src/texting_switch.rs`) and her opt-out, exactly as the goal lists:
   - email when she has an address;
   - the "Call me with the code instead" button (in `pick_code.html`, English and Spanish draft copy) when she has none and isn't opted out;
   - the "can't be sent here" line when she's opted out and has no address;
   - the Verify SMS only before the Gate C date.
   - When the call can't be placed (a cap, or 9 p.m. to 8 a.m.), the page says so and points to laftly.com/help.
   - No text on any branch.
   - The code-sent, empty-code and resend lines name email when the code went by email. In email mode, the page never says "text".
4. **Fixture-only edits** (D-6596): in `tests/integration/tests/email_pick_code.rs` and `tests/security/tests/pick_code.rs`, pass each fixture's existing secret (the one its send already uses) to the new check signatures. Change nothing else in those files.

## Rules

- Change only the owned files listed in the prompt's Scope, plus the shared paths it names: `app/picks/src/api.rs` (one `pub use` per new public item), `app/picks/Cargo.toml`, crate `CLAUDE.md`, `docs/architecture.md`, `docs/decisions.md`. Anything else is `PLAN GAP: <file>:<line>` in NOTES, with the minimal lines.
- Never weaken a test. Correct a test only toward the spec.
- No raw `sqlx::query*` and no cross-schema macros in any `app/` file, tests included (TD-SEC-10). Use `sqlx::query!`/`query_as!` on the crate's own schema, as the base files do. Integration and security tests may keep their files' existing helpers.
- Functions under 50 lines, no `unsafe`, no `#[allow]` without a reason, no commented-out code or TODOs. rustfmt style (edition 2024).
- Fake data only (555 numbers, `example.com` addresses).
- Wording: never "commission", "vetted" or "best"; Spanish copy for every new page line.
- Budget: at most 600 changed lines, not counting the copied test draft. Over that, say `PLAN GAP:`.
- You can't compile or run here: say "can't tell" in NOTES instead of guessing, and list what the overseer must run.

## Return

1. `T863.patch.txt`: one unified diff (`diff --git a/... b/...`) against the `base/` files. New files are diffs from `/dev/null`.
2. `NOTES.md.txt`: what changed per file, the tests added or changed (and why, against which TD row or decision), any `PLAN GAP:`, and open questions.
