# GROK-PF8 crosscheck: items that span several tasks

Snapshot: `repo/` at branch `claude/plan-grok-pf7b`, commit 8dfdc2d. Same rules as `GROK-PF8.md`: full repo paths, quotes script-checked, fake data only, and **can't tell (not in the snapshot: X)** for absent files. Ordering below was computed transitively over all 957 records in `kit/tasks.json`.

Order of the 8 tasks today: T579 comes before all the others. T942 comes before T574, T943, T575, T576 and T577. T943 comes before T575, T576 and T577 (T577 through T950). T578 comes before T575. **Unordered pairs that matter:** T574 and T943, T574 and T578, T577 and T578.

---

## 1. One rule for *no source composed* and *Unknown without a fresh daily Active* (T943, T574, T575, T576)

Four prompts lean on one rule that only T574 writes down:
- `kit/prompts/T574.md:9` “with no source composed or an Unknown answer it admits only on a fresh daily Active check”.
- T943 never says it: `kit/prompts/T943.md:9` “the composed source is optional, so existing app builders still compile”.
- T575 says *refuses*: `kit/prompts/T575.md:9` “Unknown uses the fresh daily Active fallback or refuses”.
- T576 says only `kit/prompts/T576.md:9` “Active and Unknown with a fresh daily Active keep it”.
- The draft says *wait*: `docs/handoff/drafts/TESTS-QJCL/qjcl_q01_live_lookup.rs.txt:97` “Unknown without fresh: wait per PICK-020, no committed eligible pick”, and so does the code: `app/picks/src/confirm.rs:131` “LookupOutcome::Unknown if fresh_daily_active => LicenseAtPick::Eligible,”.

What each choice does:
- **Fail-closed (T574's wording):** T574 must run before T943 (T943-1); T575 needs the text-pick fixtures (T575-2, BLOCKER); T576 must say whether its worker step keeps or ends a promoted pick with no source, or `tests/integration/tests/confirm_window_lapse.rs` and `tests/integration/tests/pick_moved_text.rs` go red (T576-2).
- **No source means no lookup (Unknown only from a real failed lookup):** T574 shrinks to nothing (list-A suites compose no source), T575-2 disappears, and T576-2 stays green. The production composition must then always compose a source, or the live check never runs.

Smallest plan fix: one sentence in D-6753, pasted into T943, T574, T575 and T576, with one word for the outcome (*waits*: no pick, fee, notice or charge stored). Decision 4.

## 2. Ordering of the fixture task (T574) against T942 and T943

- **T943 must depend on T574** (GROK-PF8 T943-1, merged from groups 2 and 3). T943's deps end at `kit/tasks.json:65945` “"T568"” with no T574; the ruling says `docs/handoff/drafts/GROK-PF5/FABLE-RULINGS.md:27` “(a harness task on the T767 pattern, before T943)”. No cycle. T575, T576 and T577 inherit it.
- **T942 hits a T574 file before T574 can run.** T942's Pending refusal (T942-1) reaches `tests/integration/tests/share_and_cant_take.rs:103` “let business = create(db, false, at(0)).await.expect("business");”, which T574 owns, but T574 depends on T942. Only fix (a) of T942-1 avoids reordering.
- **File order:** in `kit/tasks.json`, T574, T575 and T576 sit before T942 and T943, which they depend on. Whether the runner claims by file order: can't tell (not in the snapshot: `runner/`, `scripts/`, `kit/state.json`).

## 3. Text-pick fixtures and the wrote-again assertion: two gaps, one unowned file

`app/server/tests/opted_out_pick_route.rs` (owner T741) has two separate problems:
- **T578-2 (RED):** `app/server/tests/opted_out_pick_route.rs:311` “assert!(wrote_again(pool, &sid).await, "{words}: CON-016 follow-up");” runs on the Picked and Terms-first branches T578 replaces.
- **T575-2 (BLOCKER):** `app/server/tests/opted_out_pick_route.rs:321` “assert_eq!(picked, [format!("{} 1 page", Uuid::from_u128(0xb001))]);” needs a pick on an ROC trade with no check row (`app/server/tests/opted_out_pick_route.rs:221` “license: LicenseKind::Roc,”). `app/server/tests/text_pick_route.rs` (owner T728) has the same fixture gap.

The two don't contradict each other: one is an assertion, the other a fixture. But if two tasks own the file they must be ordered, and **T574 and T578 are unordered**.

Smallest consistent plan:
- T578 takes fix (b): with no conversation address the wrote-again follow-up is still queued, so T578 doesn't touch this file.
- T575 owns `app/server/tests/text_pick_route.rs` and `app/server/tests/opted_out_pick_route.rs`, fixtures only (files 5 to 7). T578 comes before T575 already, so even fix (a) of T578-2 stays ordered.
- T578's own new `app/server/tests/opted_out_pick_emails.rs` seeds an Active account plus one fresh Active check from the start (or uses a trade that needs no ROC), so T575's *every opted-out-pick suite unchanged* rule holds.

Alternative: T574 takes both files. Then T574 needs T578 in its deps (or the reverse) if T578 takes fix (a), and T574 should first drop its 4 untouched files (T574-1) to stay under the 12-file split rule. Decision 6.

The common fixture shape (Active row plus one fresh Active `roc` check) already exists in e2e: `tests/e2e/keyed.ts:141` “lc AS (INSERT INTO licensing.license_check (business_id, source, license_number, list_date, status, checked_at)”. T574, T575 and T576 tests all need it.

## 4. `app/messaging/templates/en.json` and `es.json` (T577 and T578)

Both tasks own both files with no deps path either way. They are listed common paths (`kit/prompts/T577.md:49` “`es.json` (only own keys, both languages, D-491)”), so this is a merge risk, not a gap: both append keys at the end of the same objects. If either task also takes `app/messaging/src/tests/template_registry.rs` (T577-1's second option, or a T578 placeholder), they must be ordered. Smallest fix: add T578 to T577's deps (T578 does not depend on anything after T577). Decision 10.

## 5. `app/server/src/lib.rs` (T577 owns; T575 and T576 edit it as a common path)

T577 owns it; T576 registers its worker step there and T575 may compose its source there, as a common composition path. T575 and T576 are unordered against T577, so this is a merge risk only. No action unless T575 takes the process-wide cell of T575-1 fix (a), which is still a one-line registration.

## 6. `app/privacy/src/conversation_email.rs` (T578 fix (a) and T947)

If T578-1 fix (a) is taken, T578 owns `app/privacy/src/conversation_email.rs` alongside T862 (an ancestor) and T947, which is unordered against T578. Add T947 to T578's deps, or take fix (b) (a prep task) and order T947 against it.

## 7. Worker promotions and the fixture pattern (T576)

The T574 pattern covers page picks only. If section 1 is ruled *fail-closed* and T576's step ends a pick with no source, two worker suites need the same fixture: `tests/integration/tests/confirm_window_lapse.rs:97` “worker_registry(&settings, stream, parts, pairs).expect("registry")” and `tests/integration/tests/pick_moved_text.rs:352`. T576-2's keep sentence avoids that.

## 8. Checked and fine across the list

- No task adds a migration, so no number clash.
- `app/picks/src/email_code.rs`: T578 then T575 (ordered). `app/picks/src/service.rs` and `app/picks/src/backup_choice.rs`: T942, T943, T576 (ordered). `app/picks/src/handlers.rs`: T579 is an ancestor of T576, so T576-1's second option is ordered.
- No owned `app/` file in the list uses raw `sqlx::query`; no new crate is needed (T575-3 has an owned route).

## Decisions for Casey

1. **T942 Pending accounts (BLOCKER):** (a) narrow the account clause to Paused, Removed, Needs review or Waitlist so Pending is treated like a missing row, and for the Inactive seed either drop the stored-check clause at selection or let T942 own `app/server/tests/confirm_press_moves.rs` for those two seeds (fewest files, no reorder); (b) a fixture task before T942 that activates about 25 suites (must be split, and must come before T574); or (c) let T942 edit those fixtures, reversing *T942 edits no fixture*.
2. **T942 auto-confirm (RED):** approve T942 also owning `tests/integration/tests/auto_confirm.rs`, fixture only (Active plus one fresh Active ROC check, no assertion change).
3. **T578 conversation address (BLOCKER):** (a) T578 also owns `app/privacy/src/conversation_email.rs`, `app/privacy/src/models.rs` and `app/messaging/src/email.rs` (files 7 to 10) and gains T947 as a dep; or (b) a small privacy-plus-messaging prep task before T578.
4. **No-source / Unknown rule (T943, T574, T575, T576):** (a) fail-closed, as T574 says: keep T574, add the text fixtures (Decision 6) and T576's keep sentence; or (b) no source composed means no lookup: T574 and T575-2 fall away, and production must always compose a source. Either way, one word (*waits*) for Unknown without a fresh Active.
5. **T575 transaction (BLOCKER):** (a) T575 also owns `app/server/src/inbound_text.rs` and looks up before `in_transaction`, with the source passed without a new `Webhooks` field; or (b) relax the acceptance to *no lookup while any row lock beyond the delivery's own inbox row is held* (still needs `inbound_text.rs`).
6. **Text-pick fixtures (T575 BLOCKER 2):** (a) T575 owns `app/server/tests/text_pick_route.rs` and `app/server/tests/opted_out_pick_route.rs`, fixtures only (already after T578); or (b) T574 owns them, drops its 4 untouched files, and is ordered against T578.
7. **T578 wrote-again with no address (RED):** (a) T578 owns `app/server/tests/opted_out_pick_route.rs` to change line 311 for two cases; or (b) keep queuing the wrote-again follow-up when there is no address (keeps the file free for Decision 6).
8. **T576 Inactive vector (RED):** (a) restate it: the committed fee row and pick-made task are expected, no charge, no pick email after the end; or (b) T576 owns `app/picks/src/handlers.rs` solely to skip a pick whose live check is pending or failed.
9. **T943 order (RED):** add T574 to T943's deps (no cycle; no real alternative unless Decision 4 (b) removes T574).
10. **Template files (merge risk):** add T578 to T577's deps, or accept a rebase on `en.json` and `es.json`.
