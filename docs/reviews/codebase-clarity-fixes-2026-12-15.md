# Codebase clarity fixes (review of 2026-12-15)

For Claude Code. Apply alongside the security and bug review. Written by a read-only review of `main` at commit `77b0d43eea12` (2026-12-15 16:41 UTC, 9:41 am MST; 887 of 987 build tasks done, stage 6). The code keeps moving, so re-check each item's facts on current `main` before you change anything.

**Two companion lists, added December 16, 2026.** Read both before you start:
- `docs/reviews/doc-trim-fix-list-2026-12-16.md`: file-by-file cuts to wordy docs, about 72,000 words removable, with the order to apply them in.
- `docs/reviews/old-brand-switch-plan.md`: plan change D-7316 renames the internal `askhava` and "Ask Hava" names to Laftly before T127 as build tasks (T1008 and T1009 prepare it; the sweep, T1010, comes in a later plan change). Do not rename anything by hand. The plan lists the few outside names Casey changes by hand. Counts by file are in `docs/reviews/old-brand-inventory.md`. Item 22 below is replaced by this plan.

## What this is

Casey's goal: a person, or a small model such as Qwen, opens this repository and can tell at once what is where, what it does and how to change it safely. Notes are short and plain. This list covers structure, naming, maps, docs and comments only. It has no bug or security findings (the other review covers those) and changes no behavior.

## How to apply it

1. Work in item order. Items 1 to 8 give the most clarity for the least risk; do them first.
2. Each item has a **Route**. Follow it, because most target files are locked or owned by queued tasks:
   - **NEW**: a new, unlocked, unprotected file. A plain branch and pull request (not `claude/task/...`).
   - **PLAN**: the file is locked (`scripts/check_plan_lock.py` LOCKED_FILES and LOCKED_GLOBS: root `CLAUDE.md`, `BUILD_BRIEF.md`, `docs/code-docs.md`, `docs/governance.md`, `kit/tasks.json`, `scripts/*.py`, `scripts/*.sh` and others) or protected. Run it as a plan change: `docs/ai-operating-manual.md` section 7 (reserve the D-number with `python3 -m runner --reserve-decision`, `Plan-Change: D-####` trailer, `python3 scripts/check_plan_lock.py --write`, the checks in step 5).
   - **FOLD Txxx**: a queued task already owns the file. Do not edit it now; add the change to that task's goal through a plan change, so the runner does it in order.
   - **QUIET**: a file move, split or rename. Do it only while no task that writes the crate is IN_PROGRESS or MERGE_PENDING (`kit/state.json` on `claude/kit-state`), one crate per pull request, moves only (no logic change), with `bash scripts/smoke.sh` green before and after. A split hot file will conflict with queued tasks, so prefer doing QUIET items after the crate's last queued task, or at the end of the build and before T171's cold-start drill, so the drill measures the result.
3. Before any move or rename: `rg -l '<old path>'` and fix every hit. Old paths are cited in `kit/tasks.json` (`owns`, `reads`, `tests` of queued tasks), crate `CLAUDE.md` and `NOTES.md` files, and docs. A queued task whose owned path moves needs a plan change.
4. Never add or remove a line above a line that another file cites as `path:N`. Edit in place (D-3856, `scripts/trace_spec.py`).
5. Never touch `claude/kit-state`. Never push to `main`. The runner's rules in root `CLAUDE.md` still hold.
6. When an item says "write", write in the house standard: say a fact once, plainly, where its reader looks first (`docs/code-docs.md` section 10).

**Done for the whole list when** a fresh session given only `AGENTS.md` finds the files for each of T171's three drill changes (raise the $75 tier's top, add a job type, reword one English text and its Spanish twin) in three lookups or fewer, without reading `docs/decisions.md`.

---

## A. Entry docs and repository map

### 1. Add `AGENTS.md` at the root: the map, commands and glossary
- **Status: added** in this pull request (`AGENTS.md`, checked against `main` at `77b0d43`). It holds the folder map, a "before you edit" list, how to find where a change goes, the commands and the glossary, and defers every rule to `CLAUDE.md`.
- **Left to do:** items 2 and 4 link to it. When T141 writes `docs/README.md`, add one line to `AGENTS.md` pointing to its change recipes. Keep the map current when a top-level folder is added or retired.

### 2. Rewrite root `README.md` for people
- **Where:** `README.md` (9 lines, not locked).
- **Problem:** it calls the product Ask Hava and sends a reader to `BUILD_BRIEF.md` (a 617-line build manual) as "start here".
- **Fix:** at most 8 lines: Laftly in one sentence; "Start here: `AGENTS.md`"; build status link (keep the existing `claude/kit-state` STATUS link); the public-repo note (keep, with Laftly).
- **Route:** NEW (unlocked edit).

### 3. Fix stale facts in the other entry docs
- **`docs/code-docs.md`** (locked): section 1 step 2 names `docs/README.md`, which does not exist yet. Make it "`AGENTS.md` (map); `docs/README.md` once T141 writes it". Its opening says "Ask Hava's code"; use Laftly. Section 2's paragraph "Until T437 makes `NOTES.md` a shared path..." is stale: T437 is DONE and `runner/verify.py` already names `NOTES.md`. Drop that interim rule (and its 2-entry cap and brand-wait sentence) so a reader does not follow a dead rule. **Route:** PLAN.
- **`docs/architecture.md`** (sections 1, 2 and 12 are not locked): the title says "Ask Hava architecture"; use Laftly. The first paragraph of section 2 ("The verified intake page dispatcher shares...", D-6091) is an intake detail that landed at the top of the processes section; move it to `docs/architecture/02-intake.md`. **Route:** QUIET (shared path; no task touching the file in flight). Line-citation rule applies.
- **`CC_START.md`**: says "start planning Ask Hava" and names an old model and the `ask-hava-build` environment. The runner now restarts itself through the keeper (`docs/ai-operating-manual.md` section 8). Add one line above the box: "Fallback only: use this when `gh run list --workflow backup-runner.yml` shows no queued or sleeping keeper run." Change only prose outside the box, because the box is the routine's prompt. **Route:** NEW (unlocked).
- **`twin/app.py`** and **`twin/twin.py`** docstrings: "The Ask Hava app as specified in Plan v9" and "Ask Hava - digital twin". Say: "Python simulation of Laftly built from the spec; a test model, not the app." **Route:** PLAN (`twin/` is in `protected_paths` in `kit/tasks.json`: harness tasks only, or a `Plan-Change` trailer).

### 4. Point root `CLAUDE.md` at the map
- **Where:** root `CLAUDE.md` (locked; T514 and T171 own it).
- **Problem:** the "Read first" list has no map and no glossary; item 4 packs three files and a decision into one line.
- **Fix:** add one line: "Map, commands and glossary: `AGENTS.md`." Split "Read first" item 4 into one line per file. Stay under 200 lines; keep lines 1 to 5 in place (they are cited).
- **Route:** FOLD T514 (it already changes this file's "Read first" for `docs/decisions-current.md`).

### 5. Cut search noise with a root `.ignore` (after the build)
- **Status: not added.** A root `.ignore` hides files from ripgrep, and Claude Code's Grep and Glob tools use ripgrep, so it would hide them from the build agents too. 20 queued tasks list `docs/handoff/` files in their `reads`, and the overseer finds the newest hand-off there. Add it only after the last task merges.
- **Problem:** a search returns history before code. `rg -l FEE-039` finds 29 files in `docs/handoff/` and 10 in `kit/prompts/` against 28 in `app/` (8 source files, 20 crate guides and notes). `kit/prompts/` is 29 MB of generated text (988 files) and `docs/handoff/` is 1,095 files of old session hand-offs, all restating rules, some with superseded values.
- **Fix (after the build):**
  ```
  # History and generated text: search with --no-ignore when you need it.
  kit/prompts/T*.md
  docs/handoff/
  .sqlx/
  sources/03_business_and_design/website_prototype/
  ```
  Then change `AGENTS.md`'s search line to say these are ignored and how to search them.
- **Route:** NEW, after the build. **Check:** `rg -l FEE-039` lists `docs/spec/fees.md`, `app/` and `tests/` first.

### 6. Make the decision digest current, or say plainly that it is not
- **Where:** `docs/decisions-current.md`.
- **Problem:** it says "Through D-4081"; the log is at D-7305. A fresh session reading the digest misses over 3,000 decisions and may "fix" a deliberate later choice.
- **Fix:** run T142 (QUEUED; T626, also QUEUED, owns the file too) early, or until it runs add to the first line: "Decisions after D-4081 are not here yet: grep `docs/decisions.md` for `D-4082` onward."
- **Route:** FOLD T142 (a plan change to bring it forward), or the one-line note as a QUIET doc edit if T142 must wait.

### 7. Give every crate a generated file map
- **Status: maps added** in this pull request as a dated snapshot: `app/<crate>/MAP.md` for all 19 crates, one line per `src/**/*.rs` file outside `src/tests/`, then a count of the in-crate tests and other folders. Each says it was generated at `77b0d43` and that `ls src/` is the truth.
- **How the snapshot was made:** each line is the first sentence of the file's `//!` header, with parenthesized lists of requirement, decision and task IDs removed, a leading ID list dropped, sentences over 160 characters cut at their first colon followed by a space, and the brand words replaced by "the service" (see the guard below).
- **Left to do:** the maps go stale as tasks add files, and no feature task may edit them (they are not in `shared_paths`; only T142 and T237 to T239, which own all of `app/`, could). Write `scripts/gen_crate_maps.py` with the rules above and a `--check` mode that fails on a stale map; run `--check` in smoke and `Ci`; add `app/*/MAP.md` to `shared_paths` so tasks regenerate it; add "File map: `MAP.md`." to each crate `CLAUDE.md` `## Detail`. Item 9's short first header line makes the maps better.
- **Watch:** `tests/docs/test_brand_literals.py` scans every file under `app/` except names in `SKIP_NAMES` (`CLAUDE.md`, `NOTES.md`, `Cargo.toml`). The snapshot passes by replacing brand words. The script can do the same, or add `MAP.md` to `SKIP_NAMES` (a plan change).
- **Route:** PLAN (new script under the locked `scripts/` glob, `kit/tasks.json` `shared_paths`, smoke and `Ci` lines); the `CLAUDE.md` lines FOLD into the compaction tasks. Until the script lands, the simplest refresh is to FOLD a map regeneration into T142, which owns all of `app/`.

### 8. Split product from build machinery in every reader doc
- **Where:** `AGENTS.md` (item 1), `docs/README.md` (T141).
- **Problem:** a reader cannot tell the app from the build harness. `tests/` mixes about 100 runner and script tests (`tests/test_runner_*.py` and others) with product tests; `docs/` mixes product docs with build history (handoffs, reviews, audits, the 701 KB `docs/for-casey-review.md`).
- **Fix:** item 1's map marks build machinery in one block. Ask T141 to keep that split in `docs/README.md` and to link `AGENTS.md`'s map, not copy it.
- **Route:** FOLD T141 (one sentence added to its goal).

---

## B. Structure and boundaries

### 9. Short, plain `//!` file headers
- **Where:** all 786 `.rs` files under `app/`; `docs/code-docs.md` section 3; `scripts/check_code_docs.py`.
- **Problem:** headers have become changelogs. Median header 10 lines; 231 headers are 15 lines or more; 123 name 20 or more IDs; 367 first paragraphs run past 150 characters. Worst: `app/intake/src/order_dispatch.rs` (88 lines), `app/picks/src/api.rs` (80), `app/portals/src/pick_flow.rs` (78), `app/server/src/inbound_text.rs` (77), `app/server/src/action_links.rs` (74), `app/server/src/business_signup.rs` (68), `app/quotes/src/api.rs` (65), `app/portals/src/business_signup.rs` (65), `app/intake/src/job_texts.rs` (60), `app/portals/src/confirm_pay.rs` (58). A first line like "The served business sign-up (BIZ-001, BIZ-016, BIZ-021, BIZ-030, CON-019, SEC-014, SEC-015, SEC-019, SEC-034, SEC-042, SEC-048; T302, T459, ...)" hides the purpose behind 14 IDs.
- **Fix:** one header shape for every file:
  ```rust
  //! Serves the business sign-up pages and their form posts.
  //!
  //! Requirements: BIZ-001, BIZ-016, BIZ-021, BIZ-030, CON-019, SEC-014.
  //! Decisions: D-2128, D-3641, D-3676.
  //!
  //! (At most 8 more lines: what the file owns and why it exists. No task numbers, no history.)
  ```
  Line 1 is one plain sentence of at most 100 characters with no IDs (item 7's map uses it). Every ID keeps a home in the file (the check that a task's requirement IDs appear in its owned files must still pass), on the `Requirements:` line or on the `///` of the function that applies it. Behavior detail moves to that function's `///`; history ("T672 added...") moves to the crate's `NOTES.md` as `(task NNN)` lines or is dropped when `NOTES.md` already has it.
- **Route:** PLAN for the standard (code-docs section 3) and a check in `check_code_docs.py`: first line at most 100 characters with no ID; header at most 15 lines; warn on existing files, fail on files a branch changes. Then QUIET, crate by crate, comment-only edits, worst files first.

### 10. Name server route files the same way
- **Where:** `app/server/src/`.
- **Problem:** eight files share a name with a `portals` file of different content: `action_links.rs`, `address_changes.rs`, `business_portal.rs`, `business_signup.rs`, `checkin.rs`, `homeowner_portal.rs`, `owner_portal.rs`, `phone_approval.rs` (and `phone_approval.rs` also in `businesses`; `job_answers.rs` in `intake`; `email_due.rs` in `messaging`; `business_contacts.rs` in `privacy`). The pattern ("portals builds the page, server serves its routes") is written nowhere a reader finds it. Server files already use a suffix for some routes (`business_leave_routes.rs`, `business_settings_routes.rs`, `owner_ai_routes.rs`) and a different one for others (`cant_take_route.rs`, `job_page_route.rs`).
- **Fix:** give every server module that serves HTTP the suffix `_routes.rs` (rename the eight above and the two `_route.rs` files). Say the pattern in `app/server/CLAUDE.md` `## Purpose`: "`portals` and other crates build pages and rules; each `server/src/*_routes.rs` serves one of them over HTTP."
- **Route:** QUIET (renames; update `pub mod` lines, `use askhava_server::<old>` in `app/server/tests/`, crate notes and docs that cite the old paths, and `kit/tasks.json` paths of queued tasks through a plan change).

### 11. Split `app/server/src/lib.rs`
- **Where:** `app/server/src/lib.rs` (3,923 lines; 3,533 before its tests; about 170 functions).
- **Problem:** its header says it is the small composition root, but it also holds router assembly, every worker handler registration, Stripe client setup, safety-call and owner-bridge handlers, notice senders and daily sweeps. `docs/code-docs.md` section 9 sends every task to add registrations here, so it keeps growing.
- **Fix:** keep `lib.rs` as the header and `pub mod` / `pub use` lines only. Move, unchanged: `build_router`, `RouterParts`, `vault_pages`, `webhooks`, `confirm_settings` and their helpers to `router.rs`; `register_handlers` and every `register_*` function to `handlers.rs`; Stripe client and hook setup to `stripe_setup.rs`; the safety-call and owner-bridge runners to `owner_calls.rs`. Then add `app/server/src/handlers.rs` and `app/server/src/router.rs` to `shared_paths` in `kit/tasks.json` and point code-docs section 9 at `handlers.rs`.
- **Route:** QUIET for the moves; PLAN for `shared_paths` and code-docs section 9. Do both in one pass so no task writes to the old place.
- **Check:** the public API is unchanged (`cargo doc -p askhava-server` item list before and after); smoke green.

### 12. Break up the other very large source files
- **Where (lines before tests, then total):** `app/intake/src/order_dispatch.rs` (3,428 of 3,542), `app/portals/src/confirm_pay.rs` (2,328), `app/server/src/business_signup.rs` (2,155), `app/portals/src/pick_flow.rs` (1,877), `app/portals/src/owner_portal.rs` (1,869), `app/intake/src/web_chat.rs` (1,815), `app/portals/src/business_signup.rs` (1,716), `app/server/src/action_links.rs` (1,628), `app/picks/src/service.rs` (1,510), `app/site/src/chat.rs` (1,462), `app/privacy/src/scrub.rs` (1,460). Python: `runner/cycle.py` (3,491) and `runner/github_env.py` (3,377).
- **Problem:** functions are short (the 50-line clippy rule holds) but files are not. A small model cannot hold a 3,500-line file and loses where a step lives.
- **Fix:** turn each into a folder module split by step or screen (for example `order_dispatch/` with `first_text.rs`, `reply_step.rs`, `steps_6_to_8.rs`, `second_job.rs`, `mod.rs`), moves only. Set a soft cap of about 800 lines before tests per file: a warning in `check_code_docs.py`, not a failure. The runner files are build machinery; leave them unless they will be maintained after the build.
- **Route:** QUIET (after each crate's last queued task); PLAN for the warning.

### 13. Make architecture section 2's crate layout match the code
- **Where:** `docs/architecture.md` section 2, the `<module>/` lines.
- **Problem:** it says each crate has `models.rs`, `rules.rs`, `status.rs`, `service.rs`, `handlers.rs` and `routes.rs`. In the code, `routes.rs` exists only in `payments` and `site` (HTTP lives in `server`); `adapters`, `core` and `site` have no `models.rs`; and most crates hold 8 to 58 files in `src/`, most of them feature files. A reader looks for files that are not there.
- **Fix:** describe what is true: "`api.rs` (the only public surface), `models.rs` (rows and queries) where the crate has tables, `rules.rs` (pure decisions) where it has some, `status.rs` (status enums), `service.rs` (orchestration), `handlers.rs` (worker tasks), and one file per feature; HTTP routes live in `server`. `MAP.md` lists every file."
- **Route:** QUIET (section 2 is not locked).

### 14. Add `tests/README.md`: which test goes where
- **Status: added** in this pull request (`tests/README.md`): one line per location with what goes there and the command that runs it, the data files, and where a new test goes.
- **Where:** new `tests/README.md`.
- **Problem:** tests live in at least ten places: inline `#[cfg(test)]`, `app/<crate>/src/tests/`, `app/server/tests/` (81 files), `tests/integration/tests/` (400 flat files), `tests/security/`, `tests/recovery/`, `tests/fixtures/`, `tests/e2e/` (Playwright), `tests/a11y/`, `tests/twin/`, `tests/contract/`, `tests/docs/`, `tests/mutation/`, `tests/perf/`, and about 100 `tests/*.py` that test the runner and scripts. Crate guides name tests by bare file name (`age_stop_races.rs`, really `tests/integration/tests/age_stop_races.rs`). Integration file prefixes are mixed (`web_`, `webchat_`, `web_chat_` all exist).
- **Fix:** one table, one line per location: what goes there and how to run it. A naming rule for new integration files: prefix with the owning crate or feature, one spelling (`web_chat_`). Do not rename existing tests now (queued tasks own them by path); list renames for after the build.
- **Left to do:** `docs/test-design.md` section 2 says contract tests live in `tests/contract/<vendor>/`; they are flat `tests/contract/test_*.py` files, and the table has no row for `app/server/tests/` (81 files). Fix both there (locked file, owned by T511, which is BLOCKED: PLAN).
- **Route:** NEW for the README (done). FOLD into the compaction tasks (T507, T509, T510, T627, T629): when a crate guide's never-break bullet names a test, give its repo path, not the bare file name.

### 15. Settings: one reference list
- **Where:** `app/core/src/settings.rs` (the `KEYS` list) and string literals of `ASKHAVA_*` names in 36 other non-test files (149 distinct names).
- **Problem:** no document lists the settings. `docs/account-checklist.md` names 11, `docs/runbook.md` 3. A maintainer cannot tell which settings exist, which are secret, or what each does without reading Rust.
- **Fix:** generate `docs/settings.md` from `KEYS` (name, secret or not, required or default, one-line meaning from its doc comment), with a `--check` mode in smoke. Where another file spells a setting name as a string literal, use the `core` constant instead, so one name has one definition.
- **Route:** PLAN (new script); the constant swaps are QUIET.

---

## C. Docs that are too long, out of date or in the wrong place

### 16. Empty architecture section 12 into its parts
- **Where:** `docs/architecture.md` section 12 (24.5 KB) and the "Parts (D-6022)" paragraph at the top.
- **Problem:** section 12 says "New notes for this section go here... until T885". T885 is DONE, but `docs/architecture/` is still not in `kit/tasks.json` `shared_paths`, so runner changelog bullets of 1,000 to 3,000 characters keep landing in the index. The "Parts" paragraph is one line of about 2,000 characters listing 20 paths.
- **Fix:** make the pending plan change: add `docs/architecture/` to `shared_paths` and `kit/prompts/TEMPLATE.md`, move section 12's bullets verbatim into `docs/architecture/harness-runner.md` and `harness-checks.md` (as D-6022 did), and replace the "Parts" paragraph with a table (section, file, one-line content).
- **Route:** PLAN.

### 17. Shorter rule text in `docs/ai-operating-manual.md`
- **Where:** sections 2 (the worker paragraph), 7 (step 4) and 8 (bullets 4, 5 and 6).
- **Problem:** single sentences of 600 to 1,500 characters with nested parentheses and four or more decision IDs each. A small model cannot pull the rule out.
- **Fix:** one rule per bullet, the rule first and plain, the decision IDs in one parenthesis at the end. No change of meaning; keep cited lines in place.
- **Route:** FOLD T514 (it owns this file).

### 18. Purpose sections say what the crate is, not what tasks built
- **Where:** `## Purpose` in `app/businesses/CLAUDE.md` ("T041 built..."), `app/licensing/CLAUDE.md` ("T034 built..."), `app/payments/CLAUDE.md` ("T225 built its first part..."), `app/quotes/CLAUDE.md` ("T044 built..."). `app/ops/CLAUDE.md` and `app/recovery/CLAUDE.md` say "Ask Hava".
- **Fix:** one or two sentences on what the crate owns now; task history to `NOTES.md` `(task NNN)` lines; Laftly for the brand.
- **Route:** FOLD into the queued compaction task that covers each crate: T627 businesses, T510 licensing, T507 payments, T509 quotes, T629 ops and recovery.

### 19. Cap new decision entries
- **Where:** `docs/decisions.md` (6.7 MB; single entries up to 19,963 characters on one line); `docs/code-docs.md` section 7.
- **Problem:** the log is append-only, so old entries stay, but new ones keep the same size, and the digest has to restate each one.
- **Fix:** add to code-docs section 7: "A new entry states the choice in its first sentence and stays under 1,500 characters; detail goes in the PR or the task report." Do not edit old entries (rule 2 of `scripts/check_pr_change.py`).
- **Route:** PLAN.

### 20. Two audit folders
- **Where:** `docs/audit/` (9 files, cited by 22) and `docs/audits/` (4 files, cited by 7; T171 owns `docs/audits/cold-start-drill.md`).
- **Problem:** two folders for one kind of document.
- **Fix:** do not move them now (T171 owns a path in `docs/audits/`). Describe both in `AGENTS.md`'s map ("`docs/audit/`: pre-build and performance audits; `docs/audits/`: phase-1 and drill audits"). Merge after the build.
- **Route:** NEW (map line); merge later.

### 21. Line-number citations: stop adding new ones
- **Where:** 1,188 files cite another file by `path:N` (1,565 into `docs/decisions.md`, 1,467 into `BUILD_BRIEF.md`).
- **Problem:** a reader has to open the cited file at that line to know what is meant, and the citations freeze those files (no line can be inserted above a cited one).
- **Fix:** keep the existing citations (rewriting them is a large risk mid-build). In code-docs section 10, add: "A new citation names an ID (requirement, decision, `TD-`) or a heading, plus a few words of what it says; cite `path:N` only for `sources/`, which has no IDs."
- **Route:** PLAN.

### 22. Short pronoun and name notes in place of rewrites
- **Where:** 1,279 uses of "her" for the homeowner in Rust comments; `askhava`, `ASKHAVA_` and "Ask Hava" across about 500 files.
- **Problem:** a reader who does not know the conventions can misread both ("her" for the homeowner; Ask Hava as a different product).
- **Fix:** for "her", none in the code; the glossary in item 1 covers it. For the old name, this item is replaced: D-7316 renames `askhava`, `ASKHAVA_` and "Ask Hava" to Laftly before T127 (`docs/reviews/old-brand-switch-plan.md`).
- **Route:** "her" is covered by item 1; the old name by D-7316 (build tasks; not part of this list).

---

## What already works and should stay

- `docs/spec/`: one requirement per line with a stable ID and its source. This is the best entry point for any model; every new doc should link to it rather than restate it.
- One crate per module with compiler-enforced layers (`kit/layers.json`, `Cargo.toml` path dependencies): the boundaries are real, not just documented.
- `api.rs` as each crate's only public surface, and `status.rs` holding every status match.
- Lints: `missing_docs` denied, functions under 50 lines, nesting at most 4, `#[allow]` needs a reason.
- Planned work already aimed at this goal; do not duplicate it: T514 (doc size budgets, handoff archive), T141 (`docs/README.md` change recipes), T171 (cold-start drill), T142 (decision digest), T507, T509, T510, T627, T629 (crate notes compaction).
