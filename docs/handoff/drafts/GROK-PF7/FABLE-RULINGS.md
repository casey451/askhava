# Fable's rulings on GROK-PF7 (December 6, 2026, about 22:05Z)

The overseer verified on main a16e117:
- **T119 BLOCKER:** `app/site/src/chat.rs:1030-1043` forces the live page whenever a number is set, and homeowner texting defaults on.
- **T853 BLOCKER:** `app/picks/src/handlers.rs:98-108` queues the pick notice with an email `to` only.
- **T906 RED:** `app/intake/src/conversation.rs:590-597` drops a NoConsent text.

1. **T119: worker only (D-6763, in #1887).** `ASKHAVA_HOMEOWNER_NUMBER` goes only into the worker's env, never into `keyedEnv`, so `/request` stays the web chat. T852's D-6187 gains the fake-carrier read.
2. **T853: build it (D-6764).** New **T579** (build, stage 5) owns `app/picks/src/handlers.rs` plus one integration test: "the pick notice carries a `texts` list built as `queue_card_notice` does; existing `to` assertions unchanged." T853's deps gain T579. T853's goal also gets "no form sign-ups; every business from the `keyed.ts`/`j2.ts` seeds" and D-6650's handyman wording.
3. **T513 (D-6765):** its record cites "the README sentence saying the brains are locked in `kit/plan.lock`", with no line number.
4. **T906 (D-6766):** a stop on a web-only request queues no SMS age text (CON-005). That case asserts `age_replies` 0 and an unchanged outbox, with its own copy of `settled`. The acceptance starts from IMPL-BD.
5. **Budgets: split all three; don't raise the limit (D-6767).** T498's plan is capped at 24 KB. Each half gets its own 800 lines.

   | Task | Keeps or takes | Size |
   |---|---|---|
   | T508 | intake | 175 KB, 22% |
   | **T627** (new) | businesses and picks | 224 KB, 28% |
   | T509 | quotes and messaging | 184 KB, 23% |
   | **T628** (new) | server | 134 KB, 17% |
   | T510 | licensing, privacy, calls and jobs | 190 KB, 24% |
   | **T629** (new) | the other seven crates | 148 KB, 18% |

   T512, T514 and T142 gain the three new tasks as deps.
6. **Regeneration (D-6768):** this plan change regenerates all prompts, so every budget is re-derived once. T513, T551 and T514 gain: "re-render only prompts whose pasted text changed; never commit `kit/tasks.json`; if regeneration would change it, restore it and report a plan gap."
7. **`left` items: T142 gets no `docs/brains/` (D-6769).** Brains leftovers go to `docs/for-casey-review.md`. Crate leftovers:
   - payments, portals and intake go to T625;
   - businesses goes to T626;
   - every other crate goes to the map's `left`, plus one line in `docs/for-casey-review.md`, with no taker promised. It is decided at T239 on measured sizes.

   Reword each "for T142" to match.
8. **Audit reports (D-6770):** T499 skips `docs/handoff/drafts/` in the cited-line scan. Crosscheck section 5's sentence goes into T498, T499, T507 to T510 and the splits: plain-text line names in the plan; the map names every guide it changes; tagged `(never N)` entries keep their own line; the acceptance command uses the merge base.
9. **Deps and the T967 guard (D-6771).** Section 6's deps are remapped to the splits:
   - T942, T944 and T949 go to T509;
   - T403 goes to T510;
   - T132 goes to T629.

   T967 gets a guard, not deps: "T967's acceptance runs the e2e and a11y `late` projects (including `tests/a11y/j_full_keyboard.spec.ts`) green for every journey spec present at claim."
10. **The web-chat start's keyboard run goes to T532 (D-6771).** T532 gets: "T532 also drives the web-chat start keyboard-only, once, with T222's keyboard Driver." T533 is unchanged.

The remaining MINORs are applied as Grok proposes (D-6772). Free IDs after this: T630 to T637.
