# GROK-PF6: pre-claim plan-gap audit of 18 late-stage tasks

Snapshot: `repo/` at branch claude/plan-grok-pf5a (main plus plan PR 1884). Every anchor below is a full repo path in this snapshot, and every quote was script-checked against the line it cites (within 3 lines). Fake data only.

## Summary

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---|---|---|
| T126 | GAPS | 0 | 0 | 4 |
| T235 | GAPS | **2** | 0 | 0 |
| T159 | CLEAR | 0 | 0 | 0 |
| T395 | CLEAR | 0 | 0 | 0 |
| T141 | GAPS | 0 | 0 | 1 |
| T142 | GAPS | **1** | 0 | 4 |
| T136 | GAPS | 0 | 0 | 2 |
| T242 | GAPS | 0 | 0 | 1 |
| T237 | GAPS | 0 | 0 | 6 |
| T238 | GAPS | 0 | 0 | 4 |
| T239 | GAPS | 0 | 0 | 4 |
| T171 | GAPS | 0 | 0 | 4 |
| T140 | GAPS | 0 | 0 | 3 |
| T511 | GAPS | 0 | 0 | 1 |
| T507 | GAPS | 0 | 0 | 4 |
| T508 | GAPS | 0 | 0 | 4 |
| T512 | GAPS | 0 | 0 | 2 |
| T552 | CLEAR | 0 | 0 | 0 |
| **Total** | **15 GAPS, 3 CLEAR** | **3** | **0** | **44** |

## Read first: the three blockers

1. **T235 Gap 1:** the owner portal ledger export its reconcile must read doesn't exist, and no task builds it. T237, T238 and T239 inherit it through their reconcile step.
2. **T235 Gap 2:** `python3 -m wargames reconcile` needs T234's `wargames/__main__.py`, which T235 doesn't own. Fix: use `python3 -m wargames.reconcile`, as T297 does.
3. **T142 Gap 1:** the phase-2 documentation pass (19 crates' notes plus everything T507 to T513 leave over) can't fit 6 files and 400 lines, and T142 has no `left` fallback.

No RED: none of the 18 changes code that an unowned test asserts. Three things changed from the group drafts. T512's BLOCKER is now MINOR (see T512 Gap 1). The common war-game gaps are counted in all three rounds. Five MINORs were added: T142 Gap 5, T237 Gap 6, T239 Gap 4, T507 Gap 4 and T508 Gap 4.

## What the snapshot lacks (applies to every "can't tell" below)

Present: `Cargo.toml`, `app/`, `migrations/`, `tests/` (including `tests/docs/`), `kit/tasks.json`, the 18 prompts, and in `docs/` only `architecture.md`, `architecture/`, `build-readiness.md`, `code-docs.md`, `governance.md`, `spec/`, `test-design.md` and `handoff/drafts/`.

Absent: `runner/`, `scripts/`, `twin/` (root), `.github/`, `.claude/`, `wargames/`, `tests/wargames/`, `stand_ins/`, `sources/`, `BUILD_BRIEF.md`, root `CLAUDE.md`, `PROGRESS.md`, `Cargo.lock`; `kit/state.json`, `kit/doc_budgets.json`, `kit/superseded_decisions.json`, `kit/plan.lock`, `kit/runner.json`, `kit/prompts/T499.md`, `kit/prompts/TEMPLATE.md`; and under `docs/`: `decisions.md`, `decisions-current.md`, `build-notes.md`, `README.md`, `for-casey-review.md`, `owner-guide.md`, `ai-operating-manual.md`, `runbook.md`, `account-checklist.md`, `release-record.md`, `threat-model.md`, `integration-closure.md`, `constitution.md`, and the folders `legal/`, `compliance/`, `phase2/`, `reviews/`, `brains/`, `audits/`, `launch/`, `archive/`, `copy/`, plus every `docs/handoff/` file outside `drafts/`.

---

## T126 (stage-5 cleanup, proof only): GAPS, 4 MINOR

**Gap 1. MINOR, kind 5 (contradiction with the task graph).**
- Evidence: `kit/prompts/T126.md:9` "This is not stage 5’s last task: the documentation pass (T498 to T514, T551 to T555) depends on it".
- But `kit/tasks.json:34710` "\"stage\": \"5\"" is T500's record, and T553 is also stage 5. T500 to T506 and T553 to T555 sit inside T126's own dependency closure, so they run before it. Only T498, T499, T507 to T514, T551 and T552 (stage 6) follow it.
- Why it breaks: the worker is told to check for an ordering that isn't true, which invites a needless hold.
- Smallest fix: replace the bracket with *(T498, T499, T507 to T514, T551, T552; T500 to T506 and T553 to T555 run before it)*, and drop its opening clause about not being stage 5’s last task.

**Gap 2. MINOR, kind 5 (pasted decision contradicts owns).**
- Evidence: `kit/prompts/T126.md:94` "T126 (QUEUED, owns `app/`) gains one sentence: if `plan_release` stays, its `///` says it has no production caller".
- T126 owns only `docs/audits/twin-chaos-phase1.md` and `docs/build-notes.md` (`kit/prompts/T126.md:37`). That duty moved to T971: `kit/tasks.json:66843` "with the truthful no-production-caller doc comment (D-5385)". Today `app/messaging/src/rules.rs:337` has no such sentence.
- Why it breaks: if T971 lands without the sentence, a worker reading D-5385 may think it must edit `app/messaging/src/rules.rs`, which it can't.
- Smallest fix: add to T126's goal *D-5385 (F11) is now T971's; T126 only verifies it*.

**Gap 3. MINOR, kind 3 (ordering).**
- Evidence: `kit/prompts/T126.md:11` "final proof-only task, with all prior phase-1 stage-5 tasks in dependency closure". T538 (`kit/tasks.json:60431` "\"stage\": \"5\"", a runner task) is the only stage-5 task outside T126's closure.
- `docs/architecture.md:370` already describes T538's change as built, so it is probably done. That can't be confirmed, because `kit/state.json` is absent.
- Smallest fix: add T538 to T126's deps. This is harmless if T538 is done, and no cycle results (computed).

**Gap 4. MINOR, kind 5 (an acceptance tool with no definition).**
- Evidence: `kit/prompts/T126.md:11` "the commented-out-code grep print zero findings in `app/` and `migrations/`". No pattern is defined anywhere in the snapshot.
- A keyword grep hits prose comments in append-only migrations, for example `migrations/0020_core_task_queue.sql:6` "-- INSERT ... ON CONFLICT ... DO UPDATE ... RETURNING", which no task can edit.
- Smallest fix: name the exact grep in T126's acceptance (and in T971's and T972's), or say that a hit under `migrations/` is reported and judged, not failed.

Can't tell: the prompt's `runner/proof.py` and `twin/__main__.py` lines, the scan scripts' reach into `migrations/`, the 48% context figure, and `docs/build-notes.md` content.

---

## T235 (money war game): GAPS, 2 BLOCKER

**Gap 1. BLOCKER, kind 4 (the ledger source can't exist).** Re-verified.
- Evidence: `kit/tasks.json:37921` "proves, to the cent, that the ledger (the owner portal's ledger export) equals the Stripe test-mode records".
- No owner route exports ledger entries. The 30-odd `/owner/...` route constants were all checked. The only owner CSV is the monthly money summary, `app/portals/src/money_view.rs:31` "pub const OWNER_MONEY_CSV_ROUTE: &str = \"/owner/money/csv\";". Its rows are expense and month totals: `app/payments/src/money_view.rs:28` "line,date,vendor,category,note,collected,set_aside,expenses,left".
- The business statement is per signed-in business and per month: `app/server/src/business_portal.rs:672` "this month's statement as a CSV download". It has no Stripe ID: `app/portals/src/business_portal.rs:594` "date,entry,job,amount\n".
- The phrase "ledger export" appears in no other task in `kit/tasks.json`.
- Why it breaks: the goal (`kit/tasks.json:37921`) treats the ledger as a separate source that the rundown and each statement "equal", and an anomaly must carry "its job and Stripe IDs". T235 owns four Python and doc files, so it can't add a route, and it must stop.
- Smallest fix, pick one:
  - (a) Define the ledger side as the business statement CSVs (per job, read inside each month of the run) plus the money-view totals, with Stripe IDs taken from Stripe.
  - (b) Add an owner ledger-entry CSV (a route plus a `payments` read) to a new harness predecessor and put it in T235's deps.

**Gap 2. BLOCKER, kind 1 (unowned entry point).** Re-verified.
- Evidence: `kit/prompts/T235.md:11` requires that "`python3 -m wargames reconcile` reports zero differences".
- That command runs `wargames/__main__.py`, which T234 owns (`kit/tasks.json:37809` "wargames/__main__.py"). T234's plan defines only `run` (`kit/tasks.json:37854` "`python3 -m wargames run --target local --smoke`").
- T297, the other add-on module, uses the module form: `kit/tasks.json:37915` "`python3 -m wargames.overload --target local`".
- Why it breaks: adding a `reconcile` subcommand means editing T234's file, which is a PLAN GAP.
- Smallest fix: change the acceptance to `python3 -m wargames.reconcile`, and make the same text change in T237, T238 and T239. The alternative is for T235 to also own `wargames/__main__.py` solely to add `reconcile` (file budget 4 to 5).

Checked and fine: deps T234 and T680, and refund paths exist. `tests/wargames/test_reconcile.py` and `docs/phase2/money-war-game.md` have no other owner. Can't tell: the pentest matrix and `docs/phase2/e2e-test-site.md` (absent).

---

## T159 (no safety numbers check): CLEAR
I checked the sole ownership of both files and that the checklist (T122) comes before it and T141 after. The existing template scan `tests/docs/test_no_phone_numbers_in_templates.py` passes (365 cases run), and its reach (`tests/docs/test_no_phone_numbers_in_templates.py:59`) doesn't include the legal page. TD-OPS-17 (`docs/test-design.md:831`) matches the goal. The record has no `acceptance` key, but the prompt names its test entry, so a done line exists. Can't tell: `docs/legal/` and `.github/`.

## T395 (Gate C preconditions): CLEAR
I checked sole ownership of the script and its two tests, and that all 14 other owners of `runner/cycle.py` are ordered with it. T141, T139 and T392 are deps. A new `scripts/` file is locked (`docs/governance.md:14`), but T395 is a harness task with the plan.lock rule pasted. No existing test asserts Gate C. Can't tell: whether gate-answer handling sits in `runner/cycle.py` or another runner file (`runner/` absent).

---

## T141 (handover pack): GAPS, 1 MINOR

**Gap 1. MINOR, kind 5 (no acceptance line).**
- Evidence: `kit/prompts/T141.md:177` "This task names no test entries: done means its acceptance line holds". T141's record has no `acceptance` key.
- Smallest fix: add the acceptance *`python3 scripts/check_doc_budgets.py` passes with `docs/README.md` in its limit; the checklist and runbook tests pass unchanged; `docs/release-record.md` lists every A-02 field*.

Worker traps, not gaps: `tests/docs/test_account_checklist.py:211` forbids the old brand word anywhere in the checklist, and `tests/docs/test_runbook.py:23` "WRAP = 80" caps the line width. Can't tell: the `docs/README.md` byte limit (`kit/doc_budgets.json` absent).

---

## T142 (stage-6 cleanup and phase-2 documentation pass): GAPS, 1 BLOCKER, 4 MINOR

**Gap 1. BLOCKER, kind 6 (budget).** Re-verified.
- Evidence: `kit/prompts/T142.md:57` "Size budget: at most 6 owned files … 400 changed lines and 54% of the context window".
- `kit/prompts/T142.md:9` adds the phase-2 pass: crate `NOTES.md`, sections 7 to 12, `docs/build-notes.md`, "and what T507 to T513 left in their maps' `left` fields".
- Compacting is not the common-path append: `kit/prompts/T142.md:55` "append one entry per line". Phase 1 treated each crate `NOTES.md` as an owned file: T507 alone had 3 files and 800 lines for two crates (`kit/tasks.json:35399`). T507 to T510 together had 22 files and 3,200 lines for 19 crates holding 4,462 `NOTES.md` lines today.
- Three of T142's six files are already taken (`docs/decisions-current.md`, its map, `docs/build-notes.md`). The `left` items are, by definition, work that didn't fit 800-line budgets. Unlike T507 to T513, T142 has no `left` field to pass work on.
- The rule at `kit/prompts/T142.md:114` makes "work cannot fit the task's budget" a PLAN GAP.
- Smallest fix, either:
  - (a) Add phase-2 notes tasks shaped like T507 to T510 after T239 and before T142, and keep T142 to the scans, the digest and `docs/build-notes.md`.
  - (b) Raise T142 to at least 26 files and 1,600 lines, and limit the notes work to lines phase 2 added.

**Gap 2. MINOR, kind 6 (the D-3891 line freeze isn't pasted).**
- Evidence: `docs/architecture.md:397` "| POST | /webhooks/stripe | payments | yes |" is cited from `kit/tasks.json:15299`. Lines 441, 450, 498, 506 and 543 are cited too, all below sections 7 to 12 (lines 303 to 371).
- `kit/tasks.json:34643` (T499) says a cited line "whose text at those lines differs from the base fails". T512's prompt carries the guard, `kit/prompts/T512.md:9` "in `docs/architecture.md` no line is added or removed between the start of section 7". T142's doesn't.
- Why it breaks: adding notes while bringing the sections up to date shifts every cited row and fails `check_doc_compaction.py`. That costs a fix round.
- Smallest fix: paste T512's D-3891 sentence into T142's goal, naming line 543 as today's last cited line.

**Gap 3. MINOR, kind 5 (sections 7 to 12 now live in part files T142 can only read).**
- Evidence: `docs/architecture.md:314` "Moved verbatim to `docs/architecture/08-contact-vault.md` (D-6022). New notes for this section go here". The same holds for sections 7 and 9 to 12.
- The parts are reads only (`kit/prompts/T142.md:45` "`docs/architecture/07-adapters.md`") and are not common paths.
- Why it breaks: a stale fact in a part needs an unowned edit. The index notes alone are reachable.
- Smallest fix: say *sections 7 to 12 means the notes in `docs/architecture.md`; a stale fact in a part goes in the report*. This is the same wording as the T512 fix.

**Gap 4. MINOR, kind 3 (ordering).**
- Evidence: `kit/tasks.json:54402` gives T761 stage 6, and `docs/build-readiness.md:45` "the stage-6 cleanup (T142) certifies this row". T143 depends on T761 (`kit/tasks.json:41304`), but T142 doesn't.
- Smallest fix: add T761 to T142's deps. No cycle results (computed).

**Gap 5. MINOR, kind 5 (no acceptance line).** Added by the combiner.
- Evidence: `kit/prompts/T142.md:126` "This task names no test entries: done means its acceptance line holds". T142's record has `"acceptance": null`.
- Smallest fix: copy the goal's done sentence, `kit/prompts/T142.md:9` "Done means every scan prints zero findings", and the three check commands into an acceptance.

Can't tell: the digest backlog after D-4447. If it is above about 300 KB of log, it is a second budget blocker; fix it with phase-2 digest pieces. Also whether a needed `## Superseded` pair requires `kit/superseded_decisions.json` (locked, owned only by digest pieces), and the scan scripts' scope (`scripts/` absent).

---

## T136 (J1 to J4 on the Railway test site): GAPS, 2 MINOR

**Gap 1. MINOR, kind 5.**
- Evidence: `kit/prompts/T136.md:9` "each journey's result, with any failure filed as a task". The same line says "it fixes nothing itself". Filing a task means editing the locked `kit/tasks.json` (`docs/governance.md:14`).
- Smallest fix: *filed as an item in `docs/for-casey-review.md`*.

**Gap 2. MINOR, kind 3 (ordering).**
- Evidence: T136's deps (`kit/tasks.json:36677` block) hold none of T975 to T992, while `docs/build-readiness.md:45` needs "J1 to J4 green on the test site (T136)".
- No later task re-runs J1 to J4, so T142 can't certify the stage-6 row if T136 runs before the web-chat and owner fixes.
- Smallest fix: add T992 to T136's deps. Through T991, T989 and T979 that covers T975 to T988, with no cycle (computed).

Checked: J1 to J4 match `docs/test-design.md:77` to `docs/test-design.md:105`, and the one owned file has no co-owner.

---

## T242 (pre-war-games review): GAPS, 1 MINOR

**Gap 1. MINOR, kind 5 (stale anchor).**
- Evidence: `kit/prompts/T242.md:11` cites `check_once`'s handler at line 693 of `app/portals/src/business_auth.rs`. That line is now `app/portals/src/business_auth.rs:693` "csrf: String,". The function is at `app/portals/src/business_auth.rs:1001` "async fn check_once(".
- Smallest fix: the anchor `:693` becomes `:1001`. Find the other call sites by grep.

Can't tell: whether the closed policy residuals in `kit/prompts/T242.md:11` mean T958 to T962, which are not in T242's deps (the D-6342 entry is cut off at `kit/prompts/T242.md:77`).

---

## T237 (war games round 1): GAPS, 6 MINOR

**Gap 1. MINOR, kind 5 (stale anchor).**
- Evidence: `kit/prompts/T237.md:9` cites `check_link_code` at line 693 and `CodeCheck::Unchecked` at line 562 of `app/portals/src/confirm_pay.rs`.
- They are now at `app/portals/src/confirm_pay.rs:712` "pub async fn check_link_code<V: VerifyAdapter + Send + Sync>(" and `app/portals/src/confirm_pay.rs:571` "Unchecked,".
- Smallest fix: 693 becomes 712, and 562 becomes 571.

**Gap 2. MINOR, kind 5 (stale anchor).**
- Evidence: the same line cites lines 302 to 303 and line 439 of `tests/integration/tests/confirm_terms.rs`.
- They are now `tests/integration/tests/confirm_terms.rs:307` "assert_eq!(answers[5..20], [CodeCheck::Ended; 15]);" and `tests/integration/tests/confirm_terms.rs:444` "async fn sec_027_a_network_failure_is_not_an_ended_code(pool: PgPool) {".
- Smallest fix: 302 to 303 becomes 307 to 308, and 439 becomes 444.

**Gap 3. MINOR, kind 5 (the owner pages show totals only).**
- Evidence: `kit/prompts/T237.md:11` "the AI calls made per abusive conversation against the AI-028 budgets (from the `ai.call_stat` counts on the owner pages)". The owner page code is `app/ai/src/health_figures.rs:6` "Counts only, never a subject or a".
- Why it breaks: the test site gives no database access, so the figure can't be read where the prompt says.
- Smallest fix: *per conversation from `ai.call_stat` grouped by `subject_id` on the local lane; on the test site, window totals from an abuser-only run*.

**Gap 4. MINOR, kind 1 (becomes a stop when a harness finding appears).**
- Evidence: `kit/prompts/T237.md:9` "fixed in this task with a regression test, in the owned folders, that fails without the fix". T237 owns `wargames/` and Rust and e2e test folders, but not `tests/wargames/`. Those files are T234's, T235's and T297's (`kit/tasks.json:37940` "tests/wargames/test_reconcile.py").
- Smallest fix: add `tests/wargames/` to T237's owns.

**Gap 5. MINOR, kind 5 (wording).**
- Evidence: `kit/prompts/T237.md:135` "This task owns no test file." This contradicts its owned test folders and the regression-test goal.
- Smallest fix: *Run `bash scripts/smoke.sh`, each new regression test, and what the acceptance line names*.

**Gap 6. MINOR, kind 5 (two opposite instructions).** Added by the combiner, same as T239 Gap 3.
- Evidence: `kit/prompts/T237.md:163` says to stop on customer copy "which owns no templates, static files, message files". But T237 owns `app/`, which holds the templates, and must fix every Medium-or-higher finding.
- Smallest fix: *a finding whose fix changes customer copy goes to the top of `docs/for-casey-review.md` as a plan-change item*.

Inherited, not counted: the reconcile command and ledger source (T235 Gaps 1 and 2). T237 owns `wargames/`, so it isn't blocked, but its acceptance text should change with T235's.

---

## T238 (war games round 2): GAPS, 4 MINOR
- **Gap 1. MINOR, kind 5:** the same AI-count source as T237 Gap 3. `kit/prompts/T238.md:11` "the AI calls made per abusive conversation against the AI-028 budgets". Fix: the same sentence.
- **Gap 2. MINOR, kind 1:** `tests/wargames/` is not owned. `kit/prompts/T238.md:37` "- `wargames/`" is its only harness entry. Fix: add `tests/wargames/` to its owns.
- **Gap 3. MINOR, kind 5:** `kit/prompts/T238.md:124` "This task owns no test file." Fix: as for T237 Gap 5.
- **Gap 4. MINOR, kind 5:** the customer-copy stop at `kit/prompts/T238.md:152` "which owns no templates, static files, message files" contradicts its owns of `app/`. Fix: as for T237 Gap 6.

Checked: it depends on T237, its owned folders are ordered, and the pasted requirements match the spec.

---

## T239 (war games final round): GAPS, 4 MINOR
- **Gap 1. MINOR, kind 1:** `kit/prompts/T239.md:9` "fixed in this task with a regression test, in the owned folders, that fails without the fix". It doesn't own `tests/wargames/`; `kit/tasks.json:37815` "tests/wargames/test_wargames.py" is T234's. Fix: add `tests/wargames/` to T239's owns.
- **Gap 2. MINOR, kind 5:** `kit/prompts/T239.md:124` "This task owns no test file." Fix: as for T237 Gap 5.
- **Gap 3. MINOR, kind 5:** `kit/prompts/T239.md:152` "which owns no templates, static files, message files, `docs/copy` or `docs/legal`", against `kit/prompts/T239.md:39` "- `app/`". Fix: as for T237 Gap 6.
- **Gap 4. MINOR, kind 5:** added by the combiner. `kit/prompts/T239.md:11` "the AI calls made per abusive conversation against the AI-028 budgets". Fix: as for T237 Gap 3.

Checked: all 9 pasted requirements match `docs/spec`. Every future file belongs to an ancestor (T234, T235, T236, T242, T243, T297, T989, T991, T992). There is no migration clash: the highest file is 0225, and 0226, 0227 and 0238 are reserved (`kit/prompts/T239.md:86`). Can't tell: the `BUILD_BRIEF.md` lines its goal cites.

---

## T171 (cold-start drill): GAPS, 4 MINOR

**Gap 1. MINOR, kind 5 (stale citation).**
- Evidence: `kit/prompts/T171.md:9` "staying under 200 lines (docs/code-docs.md section 8, D-473)". Section 8 (`docs/code-docs.md:63`) has no limit. The checker's rule is `tests/test_check_code_docs.py:118` "CLAUDE.md stays under 200 lines (D-479)", and it fails at 201.
- Smallest fix: cite D-479 and `scripts/check_code_docs.py`, and say *at most 200 lines*.

**Gap 2. MINOR, kind 5.**
- Evidence: `kit/prompts/T171.md:9` "Every gap is then fixed in the docs it names (a crate `CLAUDE.md`, `docs/README.md` or `docs/architecture.md`)". Change recipes live in `NOTES.md` (`docs/code-docs.md:18` "change recipes;").
- Smallest fix: add *or a crate `NOTES.md` (append, or edit in place a line the gap shows false)*.

**Gap 3. MINOR, kind 5 (no acceptance line).**
- Evidence: `kit/prompts/T171.md:97` "done means its acceptance line holds". T171's record has no `acceptance` key.
- Smallest fix: the acceptance is that the drill report holds, for each of the three changes, its time, its tokens before the first edit, the documents read against the T498 baseline, and each gap with the file it was fixed in. Root `CLAUDE.md` has the new section, and `check_code_docs.py` reports 0 problems.

**Gap 4. MINOR, kind 5.**
- Evidence: `kit/prompts/T171.md:15` "Create `claude/task/T171-cold-start-drill` from the latest `main`; work only there." The goal requires a throwaway branch: `kit/prompts/T171.md:9` "three typical changes on a throwaway branch that is never merged".
- Smallest fix: *the drill runs on a local throwaway branch from the same base, never pushed; only the report and doc fixes go on the task branch*.

Checked: co-owners of root `CLAUDE.md` (T514 first) and `docs/README.md` (T141 first) are ordered, and `docs/spec/fees.md:5` matches the drill's fee fact. See the crosscheck for `kit/doc_budgets.json` headroom (can't tell).

---

## T140 (final audit): GAPS, 3 MINOR

**Gap 1. MINOR, kind 5 (becomes a stop at the first Critical or High finding).**
- Evidence: `kit/prompts/T140.md:9` "Fresh Opus audit: no open Critical or High findings". T140 owns only two doc and test files and has no `acceptance` key.
- T125's record has the escape: `kit/tasks.json:33698` "a Critical or High finding is reported at the top of the task report for a plan change".
- Smallest fix: copy T125's sentence, ending with the audit handing in either way, into T140's acceptance.

**Gap 2. MINOR, kind 5.**
- Evidence: `kit/tasks.json:33698` "tagged-release recheck is T140 (SEC-022, TD-SEC-28)". T549 and T550 say the same, but T140's goal never mentions ASVS.
- Smallest fix: add *recheck each item-level ASVS claim labelled 'not rechecked against the tag; T140'*.

**Gap 3. MINOR, kind 5.**
- Evidence: `kit/prompts/T140.md:16` "4. Load only Scope files." The reads list omits the ZAP report, which TD-SEC-28 (`docs/test-design.md:760`) says the final audit records.
- Smallest fix: add `docs/phase2/zap-report.md` and `docs/audits/phase1-audit.md` to T140's reads.

Can't tell: whether `docs/threat-model.md` (absent, owned by no task) needs an edit after review.

---

## T511 (`docs/test-design.md` preambles): GAPS, 1 MINOR

**Gap 1. MINOR, kind 5 (stale wording).**
- Evidence: `kit/prompts/T511.md:9` "`kit/tasks.json` cites 15, `:28` to `:75` and `:418`". `kit/tasks.json` now backtick-cites up to line 938 (`kit/tasks.json:52561`, T736). Line 938 is `docs/test-design.md:938` "| TD-BIZ-62 | F | S, In, A |".
- Why it breaks: cutting the section 7.15 intro shifts lines 867 and 938 and fails the check.
- Smallest fix: *cites lines up to `:938` (T736); only lines after it may be cut*.

Size target: 1% (5,144 bytes) can't be reached, since in-scope prose is only about 6.5 KB and only lines 939 to 963 may be cut. The acceptance (`kit/prompts/T511.md:11`) allows handing in nothing, so this is not a gap.

---

## T507 (payments and portals crate notes): GAPS, 4 MINOR

**Gap 1. MINOR, kind 5.**
- Evidence: `kit/prompts/T507.md:9` "A crate `CLAUDE.md` line cited elsewhere as `path:N` keeps its number and text". Nothing protects `NOTES.md` line positions, yet `app/payments/NOTES.md:227` is cited at `kit/tasks.json:36299` and `app/payments/NOTES.md:76` at `kit/tasks.json:32818`.
- Smallest fix: *no line is added or removed before line 227 of `app/payments/NOTES.md`; shorten in place there*.

**Gap 2. MINOR, kind 5.**
- Evidence: `kit/tasks.json:34643` "citations of files the map does not name are not checked". The goal asks for `CLAUDE.md` compaction but doesn't require the map to name it, so `app/payments/CLAUDE.md:17` (cited at `kit/tasks.json:32818`) would go unchecked.
- Smallest fix: *the map names each crate `CLAUDE.md` this task changes*.

**Gap 3. MINOR, kind 5.**
- Evidence: the single-leading-tag merge rule in `kit/prompts/T507.md:9` drops `(never N)` tags that `CLAUDE.md` pointers grep for: `app/payments/CLAUDE.md:13` points at `app/payments/NOTES.md:410` "- [-] (never 7) every recurring row".
- Smallest fix: *keep each `(never N)` entry a crate `CLAUDE.md` names as its own line and tag*.

**Gap 4. MINOR, kind 3 (ordering).** Added by the combiner from group note 3.
- Evidence: `docs/code-docs.md:24` condensing "is a separate change, made only while no task that writes that crate is in flight". T132, which is unordered with T507, must reword a pinned line: `kit/tasks.json:36299` "to say a later cleanup task removes it (D-5676)".
- Smallest fix: add T132 to T507's deps (no cycle; computed). Whether the runner already keeps them apart is can't tell (`runner/` absent).

---

## T508 (businesses, intake and picks crate notes): GAPS, 4 MINOR
- **Gap 1. MINOR, kind 5:** the same as T507 Gap 1, for `app/businesses/NOTES.md:222` (cited at `kit/tasks.json:47493`), `app/businesses/NOTES.md:44` and `app/intake/NOTES.md:33`. Fix: *no line is added or removed before those lines*.
- **Gap 2. MINOR, kind 5:** the same as T507 Gap 2, for `app/intake/CLAUDE.md:16` and `app/intake/CLAUDE.md:27`. Fix: the map names each `CLAUDE.md` it changes.
- **Gap 3. MINOR, kind 5:** the same as T507 Gap 3. `app/intake/CLAUDE.md:16` points at `app/intake/NOTES.md:534` "- [-] (never 86) No phone number but 911". Fix: as for T507.
- **Gap 4. MINOR, kind 3:** added by the combiner. T659 is unordered with T508, and its work makes a pinned line false: `kit/tasks.json:47493` "says the webhook's call to `mark_returned` is not wired". Fix: add T659 to T508's deps (no cycle; computed).

---

## T512 (architecture 7 to 12, build notes, operating manual, owner guide): GAPS, 2 MINOR

**Gap 1. MINOR (downgraded from BLOCKER), kinds 1 and 5: the target content mostly moved to part files T512 can only read.**
- Evidence: `kit/prompts/T512.md:9` names "`docs/architecture.md` sections 7 to 12". Since D-6022 those sections start with stubs: `docs/architecture.md:305` "Moved verbatim to `docs/architecture/07-adapters.md`", and the same at lines 314 and 338 to 350.
- The two `**Build notes** (D-3620)` stubs are now `docs/architecture/07-adapters.md:25` and `docs/architecture/10-off-database-records.md:13`. Section 12's first bullet is `docs/architecture/12-keeping-this-file-true.md:7`.
- The parts are reads only, and `docs/architecture/` isn't a common path until T885's follow-up (`kit/tasks.json:61408`).
- Why MINOR: passing doesn't need a part edit. The index still holds about 35 interim note lines in sections 7, 8 and 12 to compact. The acceptance, `kit/prompts/T512.md:11` "with architecture sections 7 to 12 in the map", is met by those index lines. The D-3891 stub and first-bullet rules hold trivially, because the parts are untouched. The stop rule (`kit/prompts/T512.md:97`) fires only when passing needs an unowned file, which it doesn't. T512 also has three owned documents of real work. The cost is lost intent, not a stop.
- Smallest fix: say *sections 7 to 12 means the interim notes in the `docs/architecture.md` index; the parts wait for T885's plan change*. After that change, name the parts in the goal.

**Gap 2. MINOR, kind 5 (stale anchor).**
- Evidence: `kit/prompts/T512.md:9` "`:397` on Nov 16, cited from `docs/compliance/`". The last existing cited line is now `docs/architecture.md:543`, cited from `kit/tasks.json:17893` (T106). So every line of sections 7 to 12 is frozen in count.
- Smallest fix: *`:543` (T106) as of PR 1884*.

Can't tell: the three owned files are absent, and so are `kit/state.json` (the D-4052 keys) and `scripts/split_arch_notes.py`.

---

## T552 (`docs/for-casey-review.md` archive): CLEAR
No `docs/for-casey-review.md:N` citation exists in the present tree. The map names the source, so D-6751's narrowed rule still covers it. T514 (`docs/archive/`) depends on T552. The source file and the files said to cite it are absent, so most content checks are can't tell. See the crosscheck for the unordered T242 append.
