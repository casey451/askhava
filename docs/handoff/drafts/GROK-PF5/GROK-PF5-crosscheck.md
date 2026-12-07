# GROK-PF5 crosscheck: findings that span several tasks

Snapshot `main` 739961b plus plan PR 1883. Ordering below was computed transitively over all of `kit/tasks.json`. Every anchor and quote was script-checked.

## 1. T942 and T943 break the same pick fixtures (one owner needed)

- Both gate selection and backup promotion on current account, licence and class. The pick tests use bare business IDs with no account or licence row: `tests/integration/tests/page_pick.rs:246` “Uuid::from_u128(0xb246 + n)”, `tests/integration/tests/backup_choice.rs:42` “Uuid::from_u128(0xb157 + n)”, on ROC trades (`tests/integration/tests/backup_choice.rs:59` “record_job_facts(db, job, "plumbing_repair", &types)”). rg: 61 test files call a pick entry point and 52 seed no licence check. Also `tests/integration/tests/tier_pick_pages.rs:90`, `tests/integration/tests/pick_bound_forms.rs:86`, `tests/integration/tests/pick_contact_choice.rs:94`, `tests/integration/tests/pick_code_limits.rs:93`, `tests/security/tests/page_pick_privacy.rs:103`.
- T943 depends on T942 (ordered), so whoever fixes the fixtures first decides what the other inherits.
- **Proposed single owner:** a new harness fixture task, before T942, that owns those pick fixture files and seeds a real Active business with a fresh daily Active check (plus an always-Active fake `LicenseSource` helper for T943). T942 and T943 both depend on it and edit no fixture. Smaller alternative: T942 owns the fixture files (budget raised), and T943 only adds a live source in its own `qjcl_q01_live_lookup.rs`.
- A third option avoids most of the RED for T942: limit submit- and selection-time refusals to stored contrary evidence (paused pest attestation, removed class, non-Active account row) and keep ROC freshness at Confirm (D-4897). T943's live gate on ROC picks would still need the fixtures fixed.

## 2. Default bodies for new trait methods (T900, T960, T953)

- `app/messaging/src/business_notices.rs:117` “pub trait SendChecks: Send + Sync {” has unowned impls, for example `app/messaging/src/outbox_sender.rs:131` “impl SendChecks for NoBusiness {”, `tests/integration/tests/left_business_notice_gates.rs:322` and `tests/integration/tests/text_send_path_review.rs:203`. T900 asks for a new method "as `may_text` and `accept_by` are" (required). T960 may add one too; its other `SendChecks` fakes (`tests/integration/tests/business_notices.rs:103`, `tests/integration/tests/confirm_reminders_sent.rs:131` and others) are T900's files, not T960's.
- `app/payments/src/charge.rs:67` “pub trait IntentStripe: PaymentsAdapter {” has 31 unowned implementors and `app/adapters/src/payments.rs:364` “pub trait PaymentsAdapter {” has 65 (T953; ancestors T132, T689, T380 also own `payments.rs`).
- **Plan-wide rule (one line in each affected prompt):** "a new method on `SendChecks`, `IntentStripe` or `PaymentsAdapter` gets a provided default body (as `app/adapters/src/payments.rs:418` `read_refund` and `app/messaging/src/business_notices.rs:139` `pick_email`); never a required method."

## 3. Migration numbers

- Reserved numbers in `kit/tasks.json` (0222 T863 to 0239 T988) are unique, and no higher number belongs to an ancestor of a lower-numbered task, which is what `tests/integration/tests/architecture_migrations.rs:6` checks: “or whose higher number belongs to an ancestor of a lower-numbered file's task”. Main already has 0224 (T936) and 0225 (T957), above unbuilt 0222/0223; neither owner is an ancestor of T863 or T901, so the rule holds. Can't tell how an already-migrated database applies a lower number after a higher one (`scripts/` absent).
- **Stale numbers in prompt prose:** T947's goal says `migrations/0231_privacy_deletion_generation.sql` (`kit/prompts/T947.md:9`; 0231 is T742's), while its owns say 0237 (`kit/prompts/T947.md:41`). The D-6333 text pasted into prompts lists old reservations (`kit/prompts/T960.md:65`: T793 0230, T821 0231, T939 0232, T947 0233, T949 0234); the authoritative numbers are T793 0233, T821 0235, T939 0236, T947 0237, T949 0238. Fix: regenerate the goal prose from `owns`.
- **T821's proposed 0240** (crosscheck of its BLOCKER) is free and above every ancestor's number; T821 has no descendant with a migration.
- **T951's inventory pin: can't tell.** Migrations from T236, T685, T742, T785, T796, T821, T939, T947 and T988 are unordered against T951 (not all create tables; T742's only replaces a check). If the pin scans all migrations for append-only tables, any of those landing later turns T951's pin red in a file their tasks don't own. Guard: "pin `APPEND_ONLY` (`app/recovery/src/restore.rs:58`) against an explicit list in owned code, not a scan of migrations".

## 4. `app/server/src/lib.rs`

- Owned outright by T945 and T950 (T945 → T950 is ordered: T945 is in T950's deps). T960 is unordered with both. `lib.rs` is a common path for composition registrations only (`kit/prompts/T960.md:49`), so a registration edit is a merge-order risk, not a gap.
- But T960's BLOCKER fix (a Hold/Away/Busy link producer next to the Confirm mint at `app/server/src/lib.rs:2738` “let link = mint_action_link(conn, target, None, (ask.now, ask.ends)).await;”) goes beyond registration. If T960 is given those lines, add T960 to T945's deps (or T945/T950 to T960's) so the three edits are ordered.
- T943's page path also uses the common `lib.rs` to compose a `LicenseSource`; T943 is an ancestor of T950 and comes after T942, so that is ordered.

## 5. T567 and T568 meet at `confirm_route.rs`

- T568 turns `app/server/tests/confirm_route.rs:944` red (T568 RED 1), and T567's acceptance lists `confirm_route` as "pass unchanged". T567 and T568 are unordered. With the fix (T568 owns `confirm_route.rs` solely to filter :944 by template), T567 is unaffected in either merge order because it doesn't edit that file. Without it, whichever lands second sees `confirm_route` red. If T568 is instead scoped to queue only from `pick_flow`, :944 stays at 1.
- Both also need a new served test from scratch on a tight budget (T567 BLOCKER, T568 budget risk); every served suite in `app/server/tests/` re-implements 299 to 726 lines of setup because there is no common helper module.

## 6. T569 and PF4's T981 (BIZ-053)

- PF4's T981-1 found the served sign-up drops both values (`app/server/src/business_signup.rs:1492` “heard_from: None,”). T569 was added for it and depends on T981 (ordered). T569 still can't carry `g` without the portals view (T569 BLOCKER). Until T569 owns `app/portals/src/business_signup.rs` (or `g` rides in the session), BIZ-053's served path stays incomplete, and T979's attribution check and T991 (which owns `app/server/src/business_signup.rs` after T569) inherit that.

## 7. Layer-8 siblings (T991)

- `portals`, `site` and `recovery` are one layer with no same-layer calls (`docs/architecture.md:244`). Any plan text that has portals call `site::api` stops the worker; the established pattern is rendering site templates from portals through `app/portals/askama.toml:5`.

## 8. Can't-tell items (consistent across all groups)

- Absent from the snapshot: `.github/`, `scripts/`, `docs/decisions.md`, `Cargo.lock`, `.sqlx/`, `kit/layers.json`, `kit/state.json`, `stand_ins/`, `sources/`, `docs/catalog/`. Anything needing them (D-6333 residual log, catalog checker, smoke/prehandin, CI wiring for new specs, which deps are already done) is "can't tell".
- Group 3 compiled T942's drafts in a scratch copy using `Cargo.lock`, catalog, legal, font and brand files copied from the Nov 30 package; its red/green results carry that caveat. No other group built or ran anything; their counts come from the drafts' recorded run results.
- T901's WIP branch and T979/T234 budgets can't be measured from the snapshot.

## Decisions for Casey

1. **T567 budget (stage 5, next):** raise to 1,000 lines, or have the overseer write `confirm_first_authorization.rs` ahead so D-6239 exempts it.
2. **T568:** approve the one-line ownership of `confirm_route.rs` for :944; optionally raise its budget to 700.
3. **T942/T943 pick fixtures:** pick one owner: a new fixture task before T942 (cleanest), or T942 owns the files, or narrow T942's selection gate to stored contrary evidence.
4. **T960:** name the Hold/Away/Busy link producer (and order T960 against T945/T950 for `lib.rs`), or drop those vectors.
5. **T962:** add a messaging portal-notice reader and `app/server/src/homeowner_portal.rs`, or defer the M14 fallback.
6. **T947:** add `scrub_context.rs` and `picture_text.rs`, or amend the goal to capture at `store`.
7. **T989:** allow one new e2e spec, or accept a recorded ad hoc browser run, or narrow "browser proof".
8. **Plan-wide:** adopt the default-body rule for `SendChecks`, `IntentStripe` and `PaymentsAdapter`, and regenerate prompt prose migration numbers from `owns`.
