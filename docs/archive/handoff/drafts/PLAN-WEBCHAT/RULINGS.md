# Fable's rulings on PLAN-WEBCHAT (Dec 1 2026, about 23:40Z)

## Rulings
- **Q1: A.** Non-portable: bind on first admitted POST to a digest of `ChatCsrf`; expiry 1h unverified, 24h verified. The token is a stable hash of the pre-session cookie (`app/portals/src/session.rs:328-338`). That cookie has no Max-Age, and the token changes when a portal session cookie appears; in both cases she starts a new chat.
- **Q2: A.** 10 new sessions per trusted IP per clock hour and 10 pre-code turns per session lifetime, matching `REQUESTS_PER_IP` (10/h) and the draft's `ALLOW=10`. Refuse a missing IP only in the live environment; elsewhere use one shared bucket (router tests post without one).
- **Q3: A, with the registry in `businesses`, not `intake`.** `kit/layers.json` lets intake call businesses but not the reverse, so an intake table can never serve sign-up. No owner-portal code setting exists; sign-up's `g_code` check is syntax-only (`app/businesses/src/signup.rs:181-189`). No legacy repair task: nothing is deployed before Gate C (D-6341); T979 asserts no unregistered source remains.
- **Q4: B, stage 6.** Stage 5 has 69 tasks left with a 19-task chain to T126; T975 cannot start before T901/T801/T860, and four more serial Opus tasks ahead of T971 would break Dec 3. Follows D-6304 and degrades nothing: all eight stay Gate C blockers ahead of T950/T299/T943, and T550/T125 list W01-W08 as open, uncertified.

## Order
- T975-T978 and the two new tasks below: `stage "6"`, `phase 2`; keep their T126 dep, add T127 (the validator requires phase-2 work after the checkpoint).
- Drop the proposed T127 edit (`deps_add T978`): it would be a cycle. T971 unchanged.
- Keep the renumber (0226-0228 for the fixes, then 0229-0237 for the later stage-6 owners) and the nine `deps_add T977`: T742, T821 and T947 reach T299, so V9 fails without it.
- Build on current main, which now includes D-6334 (T966-T972; T126 deps changed).

## Scope
- **T975:** one mechanism; files raised to 7 (see Defects).
- **T976: split.** T976 keeps W04+W05 (they interlock on the first admitted POST; migration 0227; 8 files/600). New **T980** takes W06 (`app/site/src/chat.rs`, `app/site/templates/request.html`, `tests/integration/tests/webchat_w06_field_limits.rs`; 3 files/250, no migration). Order T976 -> T980 -> T977.

## Defects to fix
- **T975:** the goal guards post-code dispatch, but `app/intake/src/web_dispatch.rs` (T864/T858/T859/T860/T801) is in neither owns nor reads: add it to owns (files 7).
- **T977:** rename the migration `migrations/0228_businesses_source_codes.sql`; also own `app/businesses/src/source_codes.rs` and `app/businesses/src/api.rs` (files 7); intake reads through `businesses::api`.
- **New T981** (stage 6, phase 2, after T977 and T785, before T979): the owner-portal code page and the sign-up `g_code` registry check. T979 `deps_add` T980, T981.
- **T978:** smallest fix is `entry == Entry::Carrier` at `app/intake/src/replies.rs:345` (`Entry` is already there). Do not thread a new type through `service.rs` (unowned).
- **Nine migration-owner appends:** "stage-5 web-chat" becomes "stage-6".
- **T975-T978, T980 acceptance:** add "run the copied tests unchanged before the fix and record the reds", since the reds were proven on pre-T801 code.
- **T976/T980:** write the Q1/Q2 numbers into the decision (no spec line holds them).

## Decision text (overseer assigns the number; use D-6342)
D-6342: CR-WEBCHAT W01-W08 (19 reds on main 3cb8aef) are fixed in stage 6 as Gate C blockers ahead of T950, T299 and T943 by T975 (W01-W03, 0226), T976 (W04-W05, 0227: non-portable chat bound to the pre-session proof, 1h/24h expiry, 10 sessions per IP per hour, 10 pre-code turns), T980 (W06, 1,000 characters refused), T977 (W07, owner-set codes in a `businesses` registry, 0228, unknown becomes web), T981 (owner page and sign-up check), T978 (W08, carrier entry only) and T979 (served proof); stage-6 migrations move to 0229-0237, stage 5 is unchanged, and the audits report W01-W08 as open.
