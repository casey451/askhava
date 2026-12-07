# GROK-PF7 crosscheck: issues that span several tasks

Same snapshot and rules as `GROK-PF7.md`. "Computed" means a script over `kit/tasks.json` (946 tasks, transitive deps). Absent files and the can't-tell wording are listed once in `GROK-PF7.md`. Every suggested dep below was checked cycle-free.

## 1. The homeowner number on the keyed web binary (T119 against T852, T853, T532, T533, T222)
- T119 is unordered with all four journey variants (computed). Once it lands, keyed `/request` shows `app/site/templates/request.html:33` "Text {{ live_number }} from your phone to continue." whenever homeowner texting is on (T119 Gap 1).
- T533 is safe: its draft switches to web-and-email first (`docs/handoff/drafts/TESTS-17/j1_j2_web_email.spec.ts.txt:50`). The T852, T853 and T532 drafts never open `/request`.
- T852's D-6187 sentence then goes false (T852 Gap 2). Two header comments also go false, comments only: `tests/e2e/j1_homeowner.spec.ts:9` "This harness sets no homeowner number" and `tests/e2e/web_chat.spec.ts:8`.
- T222's j1_full flows: can't tell (not in the snapshot: the TESTS-13 j1_full drafts). Any web-chat step there must run in web-and-email or with texting off.
- **One plan edit:** whichever T119 fix Casey picks (Decision 1) also covers T222; T852's D-6187 gains the fake-carrier fallback.

## 2. Context budgets and prompt regeneration (T509, T510, T513, T551, T514; also T507, T508)
Groups 4 and 5 raised the same drift from two sides; reconciled here. Measured with the snapshot formula (`tests/test_gen_prompts.py:338`), owned files counted in full, the unwritten plan not yet counted:

| Task | Stored | Measured now | Limit | Effect |
|---|---|---|---|---|
| T507 | 32 | 37 from owned notes alone, plus its prompt | 45 | drifted; over 45 with a plan above about 40 KB |
| T508 | 37 | 50 from owned notes alone (399,856 bytes) | 45 | **over the limit today** |
| T509 | 33 | 43 | 45 | over with a plan above 21,844 bytes (T509 Gap 1, MINOR) |
| T510 | 38 | 45 (44.9) | 45 | over with any plan above 805 bytes (T510 Gap 1, RED) |

- **Claim side:** plan health refuses a claim whose measured context is over the limit (`docs/architecture/harness-checks.md:13` "(a) its measured context against its limit"). So T508 is refused today and T510 once T498's plan exists. T512, T514 and T142 all depend on T508 and T510 (computed), so the whole tail of the compaction pass waits on two splits. PF6 rated T508's budget MINOR; on this snapshot it is a claim hold.
- **Branch side:** no branch test fails on drift: plain `--check` only notes it (`tests/test_gen_prompts.py:353`), and prehandin runs plain `--check` (`tests/test_prehandin.py:185`). That's why T510's RED rests on plan health, not on `validate_tasks.py` as the group draft said.
- **Regeneration side:** T513 and T551 must regenerate when pasted brain text changes, and T514 after its template change. A regeneration writes back every budget more than 3 points off (`tests/test_gen_prompts.py:387` "past 3 points strict fails until regenerated"), so at least the four rows above. `kit/tasks.json` is Blueprint (`docs/governance.md:14`). That makes T513 and T551 RED; T514 is a harness task, so MINOR with a can't tell.
- **One plan edit:** split T508 and T510 (T509 too, or cap the plan at 20 KB), and add one sentence to T513, T551 and T514: *re-render only prompts whose pasted text changed, with their stored budgets; never commit `kit/tasks.json`*. A plan-change session that re-derives the budgets once before T513 starts removes the regeneration risk for all three.

## 3. Who takes the `left` items (T509, T510, T513, T551, T142)
- T142 is the declared taker (`kit/tasks.json:41152` "what T507 to T513 left in their maps' `left` fields"). It owns `app/`, so it can finish crate notes from T509 and T510, but PF6's T142 Gap 1 (6 files, 400 lines) still applies.
- It can't take brains leftovers: it doesn't own `docs/brains/` (`kit/tasks.json:41248`), and its goal leaves out T551 and T552. So T513 Gap 5 and T551 Gap 3 promise savings nobody can make.
- Line budget: a rewritten note costs about 3 changed lines, so 800 lines covers about 260 entries against 1,052 (T509) and 1,189 (T510) lines. Most of the overflow lands on T142.
- **One plan edit:** T142's goal reads *T507 to T514, T551 and T552*, and T142 owns `docs/brains/`, or the brains leftovers go to `docs/for-casey-review.md`.

## 4. Committed audit reports pin lines
- `docs/handoff/drafts/GROK-PF2/GROK-PF2.md:97` and `docs/handoff/drafts/GROK-PF2/GROK-PF2.md:482` cite intake notes line 418 and businesses notes line 225 in backticks. T499's check pins both for T508's map.
- The same happens to GROK-PF6 (payments notes 227, businesses notes 222) and this report (jobs notes 108, adapters notes 26, calls notes 4, core notes 74, and the messaging, server and core guides) if they are committed under `docs/handoff/drafts/`. GROK-PF4 there pins none of these files.
- **Fix in T499's goal:** skip `docs/handoff/drafts/` in the cited-line scan, or keep audit reports out of the tree.

## 5. T499's rule texts, unnamed guides and tags (T499, T509, T510, T498)
- T499 Gap 1: the goal's first rule text still asks for a whole-tree check; D-6751 governs.
- Because D-6751 checks only map-named files, a crate guide changed but not named in the map escapes both the lossless check and its pins (T509 Gap 2, T510 Gap 4). The same holds for T507 and T508 (PF6).
- Merging lines can drop `(never N)` tags that guides point to (T509 Gap 3, T510 Gap 5). Whether `check_code_docs.py` catches it: can't tell (not in the snapshot: `scripts/`).
- A plan written with backticked line ranges pins them (T498 Gap 1).
- **One plan edit** across T498, T499, T507 to T510: plain-text line names in the plan; the map names every guide changed; tagged `(never N)` entries keep their own line; the acceptance command uses the merge base.

## 6. Crate writers in flight during condensing (T509, T510)
`docs/code-docs.md:24` allows condensing only "while no task that writes that crate is in flight", but `docs/code-docs.md:20` allows two per crate. The live cap is can't tell (not in the snapshot: `kit/runner.json`).

| Add | To deps of | Why |
|---|---|---|
| T942, T944 | T509 | both own `app/quotes/CLAUDE.md` (`kit/tasks.json:65069`, `kit/tasks.json:65284`) |
| T949 | T509 | owns `app/messaging/CLAUDE.md` (`kit/tasks.json:65814`) |
| T132 | T510 | rewords pinned adapters notes line 26 (`kit/tasks.json:36299`) |
| T403 | T510 | builds the text calls notes line 4 still lists (`kit/tasks.json:10997`) |
| new pick-text task | T853 | T853 Gap 1 |

## 7. The web-chat start's keyboard run (T532, T533)
Each prompt hands it to the other (`kit/prompts/T532.md:9`, `kit/prompts/T533.md:11`), so nobody drives the web-chat start keyboard-only. **One sentence in both:** either *T533 drives the web-chat start once with T222's keyboard Driver*, or *T532 also runs the web-chat start keyboard-only*.

## 8. The e2e business sign-up limit (T853, T533, T851, T968)
The limit is 5 per day on real time (`app/portals/src/limits.rs:50`). Main uses 3 (`tests/e2e/business_signup_served.spec.ts:128`, `tests/e2e/j2_business.spec.ts:44`, `tests/e2e/j2_business.spec.ts:66`). The late project then runs T533, T851, T853 and T968 in file order, so T968's sign-up is the 6th even with T853 at zero. This corrects PF2's order of failure. Fix: T853 makes no sign-ups (T853 Gap 3), plus PF2's T968 remedy (clear the bucket narrowly, or reuse T851's business).

## 9. T967 against the journey specs (T852, T853, T532, T533)
T967 owns `tests/e2e/j1_full.ts`, `j2_full.ts`, `keyed.ts` and `playwright.config.ts`, and is unordered with all four (computed). Its guard doesn't name the a11y `late` run of `tests/a11y/j_full_keyboard.spec.ts`, which imports the same helpers. Not a confirmed gap. Guard: name that run in T967's guard, or add the four to T967's deps.

## 10. T901 and the IMPL-BD patches (T823, T906)
Both patches were written on main plus T901's WIP (D-6744), and T901 owns `app/intake/src/replies.rs` ahead of both. Once T901 lands, rerun the claim-time patch check; can't tell from this snapshot.

## 11. Smaller items
- **T499 then T514 in the CI workflow:** T514 cites workflow line 32 (`kit/prompts/T514.md:9`); if T499's new step lands above it, that anchor goes stale. Can't tell (not in the snapshot: `.github/`). Fix: T499 adds its step after line 32, or updates T514's anchor.
- **T514 headroom for T141 and T171:** both later add to files T514 caps at about 10% headroom, and neither owns `kit/doc_budgets.json` (only T142, after both). Can't tell (not in the snapshot: root `CLAUDE.md`, `docs/owner-guide.md`). Guard: size those two limits with their additions in mind (as PF6 section 8).
- **Pick-by-text and stage 6:** T958 and T968 promise to scan all business text records; until T853 Gap 1 is fixed, those scans see card texts only.
- **Stale coverage anchor:** `tests/coverage_floor.json:44` points at workflow lines 585 to 588; on the Nov 30 copy that step is at 683 **[older copy]**. Nothing checks it.

## Decisions for Casey
1. **T119 homeowner number (BLOCKER):** (a) T119 also owns `web_chat.spec.ts` and `web_chat_errors.spec.ts`, solely for a texting-off `beforeAll`/`afterAll` (files 5 to 7); (b) give the number to the worker only, changing D-5716's wording; or (c) seed texting off in `webserver.ts`, against D-5716.
2. **T853 pick notice by text (BLOCKER):** (a) add a narrow stage-5 task owning `app/picks/src/handlers.rs` before T853, or (b) narrow T853 to the card by text and log the pick residual against a named task.
3. **T513 README line 3 (BLOCKER):** (a) cite that line without a number in T513's record, or (b) give T499's map an `allow_cited` list.
4. **T906 web-only age stop (RED):** confirm that a stop on a web-only request queues no SMS age text, so that one case asserts 0.
5. **Compaction budgets (T510 RED, T508 held):** (a) split T508 and T510, and T509 or cap the plan at 20 KB; or (b) raise the docs limit for these tasks.
6. **Regeneration (T513, T551 RED; T514):** (a) one sentence: re-render with stored budgets and never commit `kit/tasks.json`; (b) a plan-change session re-derives all budgets before T513; or (c) a `--keep-budgets` flag from a harness task.
7. **T142 and `left`:** (a) T142 owns `docs/brains/` and its goal names T551 and T552, or (b) the brains leftovers go to `docs/for-casey-review.md`.
8. **Audit reports in the tree:** (a) T499 skips `docs/handoff/drafts/` in its scan, or (b) keep GROK reports out of the repo.
9. **Deps:** approve the section 6 additions, and decide on T967's guard or deps (section 9).
10. **Keyboard run of the web-chat start:** T533 or T532 (section 7).
