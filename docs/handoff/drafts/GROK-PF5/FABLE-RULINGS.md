# Fable's rulings on GROK-PF5 (December 6, 2026, about 20:40Z)

Items 1 and 2 (T567, T568) are applied in D-6752. Items 3 to 8 are still to be filed as one stage-6 plan change. Before filing:
- run `validate_tasks.py` (watch for cycles and the V9 migration order);
- place new tasks in `kit/tasks.json` just before their first dependent;
- respect the line caps (build 600, harness 800) and the 5,500-character goal cap. Put long notes in the decision entry.

## 3. T942 / T943 (changed from Grok)

- **T942's selection gate is narrowed.** Append: "At quote submit and selection, refuse only on stored contrary evidence (account row not Active, paused attestation, removed class or holder, latest stored check not Active). A missing row is not refused there; ROC freshness stays at Confirm (D-4897) and the live lookup is T943's."
  - T942 then edits no fixture.
- **T942 also owns `app/picks/src/auto_confirm.rs`** (files 9 to 10): "auto-confirm runs the full Confirm check before `charge_off_session`".
  - Grok's two MINORs are mechanical: GATEC2 q02 as the only source, and drop the missing results file.
- **T943 is narrowed to the page path (`pick_flow`).**
  - The lookup happens in the caller, before the transaction.
  - The picks entry-point signatures don't change.
  - The composed source is optional, so existing app builders still compile.
  - Drop `app/intake/src/text_pick_reply.rs` from its owns.
- **New T575** (after T943 and T825): the text-pick live lookup.
  - Owns `app/intake/src/replies.rs`, `app/intake/src/service.rs`, `app/intake/src/text_pick_reply.rs` and `app/picks/src/email_code.rs`.
  - The lookup happens before the transaction at `replies.rs:180`.
- **New T576** (after T943): backup promotion.
  - Promotion commits with stored-only revalidation and queues a worker step.
  - That step makes the one lookup outside any lock, then, under the commit lock, ends the pick as ineligible (PICK-020) on Inactive.
  - Owns `backup_choice.rs` and a new `app/picks/src/backup_live_check.rs`.
  - Needs a pre-claim scout before it starts.
- **New T574** (a harness task on the T767 pattern, before T943): served page-pick fixtures on ROC trades get an Active account and a fresh Active check, with no assertion change.
  - Build the owns list from a scratch run. Split it if it's over 12 files.
- T575 and T576 remain Gate C blockers (Q01).

## 4. T960: build the producer; don't drop the vectors (BIZ-038)

- **New T577** (build): "Hold for 2 more hours" in the pick-notice and Confirm-reminder emails; Away, Busy and Pause in the job-card email.
  - Deps: T960's current deps plus T945 and T950, for `lib.rs` ordering. Check this doesn't make a cycle.
  - Owns the `NoticeChecks` mint lines in `app/server/src/lib.rs`, `business_notices.rs`, and its keys in `en.json`/`es.json`.
  - Its customer copy goes through the copy panel.
- T960's deps gain T577.

## 5. T962: don't defer

- Add to owns: a new `app/messaging/src/portal_notice.rs` (a reader, exported through `api.rs`) and `app/server/src/homeowner_portal.rs` (solely to pass `id_secret`).
- The token comes from `askhava_jobs::api::quote_token::issue`.
- Files 4 to 6; lines 350 to 450.

## 6. T947: capture at admission

- Don't capture at `store`: a deletion between the fetch and `store` would be missed.
- Add `app/privacy/src/scrub_context.rs` and `app/intake/src/picture_text.rs`, solely to capture the generation before `source.fetch` and pass it on. Files 10 to 12.
- Mechanical: fix the prose to 0237 and add E02.

## 7. T989

- Owns a new `tests/e2e/owner_digest_ack.spec.ts` (files 1 to 2).
- Replace "no … test edits" with "no edits to existing tests".
- Check that the Playwright config glob picks the new spec up in Ci.

## 8. Mechanical, apply as Grok proposes

- **Default-body rule** for new methods on `SendChecks`, `IntentStripe` and `PaymentsAdapter`: T900, T960, T953 and T577.
- **T821** splits its migration into 0235 (messaging) and 0240 (ops); files 4 to 5. Drop the "T742's 0226 table" wording.
- **T825** owns `app/intake/src/web_dispatch.rs` (files 8 to 9); `name_es` is optional.
- **T569** owns `app/portals/src/business_signup.rs` for the `Entered` fields only (files 4 to 5). Drop "passes Ally" from its Rust cases.
- **T991** renders `sign_in_needed.html` through a portals Askama struct, with no `site::api` call from portals, and covers the business realm only.
- **T951** pins against an explicit list, not a scan of migrations.
- **T950**: the 11th send comes from an admitted session.
- All the remaining MINOR anchor and reads refreshes in `GROK-PF5.md`.

Free IDs after this: T578 and T579.

## Added (20:35Z): PICK-030 gap, new T578

PICK-030 (`docs/spec/quotes-pick.md:34`) needs two emails that don't exist yet: the Terms-line email with a one-time Pick button, and the pick-confirmation email.
- `opted_out_yes` (`app/picks/src/email_code.rs:207`) and `answer_opted_out_pick` (`app/intake/src/text_pick_reply.rs:82`) store the pick and send nothing.
- D-1612 item (2) left both emails unbuilt.
- `docs/for-casey-review.md:3795` says the wrote-again follow-up stands in until they exist.

File **T578** with this goal: "messaging and server: an opted-out homeowner's '<n> YES' sends, to her conversation address only, the Terms-line email with a one-time Pick button (before the Terms line) or the pick-confirmation email (after a pick), in English and Spanish, replacing the wrote-again follow-up on those branches; never a text."
- Order it after T863 and T568.
- Its copy goes through the copy panel.

Keep T579 free.

## Turnover (Fable)

This session stops after #1884 merges. A one-shot takeover session continues: it files the stage-6 plan PR (items 3 to 8 plus T578) and watches the lanes.
