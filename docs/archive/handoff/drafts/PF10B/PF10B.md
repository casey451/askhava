# PF10B — pre-claim plan-gap audit

Snapshot identified by the job: `claude/plan-d6829`, commit `03ccd97`, 2026-12-07. Read-only review of the supplied archive. No repository changes made. Paths below are relative to `repo/`; patch line numbers refer to the supplied text files, not to hypothetical patched source.

## Summary

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---:|---:|---:|
| T298 — AI endpoint/client | GAPS | 0 | 0 | 1 |
| T934 — closed age-stop relaxations | GAPS | 1 | 1 | 1 |

**Claim recommendation:** T298 can proceed after refreshing its anchor. Correct T934's acceptance/goal contradictions before claiming it. No additional code-file ownership or dependency edge is established as necessary by this static pass. The T934 Rust draft applies cleanly in patch-context checks; its documentation hunks do not. Neither task is certified build-green by this review.

## T298

### T298-1 — MINOR — kind 5: stale settings-key anchor

Evidence:
- `kit/prompts/T298.md:9`: `app/core/src/settings.rs:156` to `:158` identifies the three existing AI keys (the stale cite is also repeated later in that paragraph).
- `app/core/src/settings.rs:156-161`: `"ASKHAVA_ADAPTER_MODE_STRIPE",`, `"ASKHAVA_STRIPE_BASE_URL",`, comment, then `"ASKHAVA_AI_MODEL",`, `"ASKHAVA_AI_TIMEOUT_SECONDS",`, `"ASKHAVA_AI_DAILY_CAP",`.

Why: the cited range now locates Stripe settings and a comment rather than the AI keys. The named-key draft hunk itself applies successfully; this is not an ownership or compilation blocker.

Smallest plan fix: refresh both references to `:159-161` or cite the names alone; regenerate the prompt.

### T298 — negative findings and checks

**Caller and settings compatibility (kinds 1–2).** `app/core/src/settings.rs:438` defines core `Settings`; `:516-522` parses through `collect` and `:975-981` rejects unknown keys. The draft at `docs/handoff/drafts/STAGE6-A/T298.patch.txt:523-525` adds the three names to the whitelist only. It does not add public fields or change the core constructor. The similarly named literals in `app/intake/src/rules.rs:46` and `app/intake/src/tests/prop_consent_first.rs:62` belong to intake's separate `Settings`, not the core struct. No mandatory caller edit follows from this draft. The adapter's trait remains in `app/adapters/src/ai.rs:24-30`; the existing constructor at `:48` and implementation at `:64-75` remain unchanged. Existing `StandInAi::new` calls at `app/adapters/src/tests/ssrf_guard.rs:316,321-322,595` and `app/ai/src/tests/adapter_calls.rs:338` therefore retain the same signatures. `app/ai/src/models.rs:251` uses generic `AiAdapter`, not an exhaustive endpoint enum. No established unowned assertion break.

**Ordering (kind 3).** Parsed the complete `kit/tasks.json` graph and computed the transitive dependency closure (834 ancestors for T298). All other explicit owners of the seven owned files are predecessors: T011 (`settings.rs`), T016 (`adapters/Cargo.toml`), T176 (`ai.rs`), T966 (`Cargo.lock`). T376 is a direct prerequisite. T299 explicitly depends on T298 (`kit/tasks.json:38615-38626`); its title/goal describes the startup composition. Do not add startup wiring to T298 merely because `app/server/src/lib.rs:119` currently only calls `Settings::from_pairs`. The prompt at `kit/prompts/T298.md:9` explicitly says “Nothing in the app calls the new client yet”. The running-process enforcement belongs to T299. A missing future T299 integration is not a T298 plan gap.

**Draft and fixtures (kind 4).** Ran `git apply --check --verbose docs/handoff/drafts/STAGE6-A/T298.patch.txt` against the supplied extracted tree: all ten file hunks pass; architecture hunk offsets by eleven lines. This confirms patch context, not Rust type checking. The current `VendorHttp::new` and `request` signatures (`app/adapters/src/base.rs:373-379,384-389`) match the draft (`T298.patch.txt:258-275`). `app/adapters/src/base.rs:326-332` actually sets `.redirect(reqwest::redirect::Policy::none())` and `.no_proxy()`. Offline redaction test builds a request (`T298.patch.txt:469`) and invokes a client with an invalid newline header (`:491-495`), which fails in `sensitive_header` (`:280-284`) before `.json(...).await` (`:293-295`). No live credential or external network test is needed. The draft's mode and base restrictions, sensitive header, fixed API host, and unchanged stand-in are consistent with the intended boundary. Explicit port 443 is allowed in the goal at prompt :9 (“port 443”) and draft :189-190,414; TD-AI-23's shorter URL wording could be clarified but is not a demonstrated failing assertion or host escape.

**Rules and dependencies (kinds 6–7).** The only added dependency is `tracing-subscriber = { workspace = true }` (`T298.patch.txt:43`); it is already in `Cargo.toml:67` and `Cargo.lock:5232`. The adapter manifest and lockfile are owned, so no new library decision or ownership expansion is established. The proposed owned edits have 411 additions and eight deletions by `git apply --numstat`, of which 186 additions are the ahead-written test (exempt per prompt :83 / D-6239). That leaves 233 changed owned lines counting additions and deletions; all patch lines including docs are 425 gross, 239 excluding the 186 test lines. Both are below T298's actual **400** changed-line limit (`kit/prompts/T298.md:57`), not the generic 600 mentioned in the job. No new raw SQL, cross-schema query, migration, e2e/a11y phone or street fixture. New functions in the draft are short; the longest test runs from patch :455-502 (48 lines including signature and closing brace). Largest new test file is owned. No mandatory change to architecture/layer tests established. Historical test claims in `NOTES-T298.md.txt:11-17` include 80 adapter and 56 core passing tests, but also three database-dependent AI failures and missing smoke/prehandin/Ally runs; do not treat those claims as a fresh run on this snapshot.

## T934

### T934-1 — BLOCKER — kind 5: differential acceptance prohibits the required wrong-tier correction

Evidence:
- `kit/prompts/T934.md:9`: “The false stops of CR-AGE2 rows AGE2-015 to 019, 021 to 032 and 042 ... go to their expected result”.
- `kit/prompts/T934.md:11`: “every changed result is a None where main stopped and matches a listed form.”
- `docs/handoff/drafts/CR-AGE2/CR-AGE2-vectors.csv:44`: `AGE2-042,wrong-tier,tengo 16 años pero en realidad 12 años de experiencia,Under13,Under18`.
- `docs/handoff/drafts/STAGE6-A/T934.patch.txt:262`: `td_int_61_t934_age2_042: "tengo 16 años pero en realidad 12 años de experiencia" => U18;`.
- `docs/handoff/drafts/STAGE6-A/NOTES-T934.md.txt:32`: “84 go from a stop to None and 1 (AGE2-042) goes from U13 to U18.”

Why: fixing the invalid correction target must preserve the earlier valid age 16, returning Under18, not None. A worker cannot simultaneously satisfy the goal, required test and literal differential predicate. Changing the test to None would let an acknowledged minor continue; retaining Under13 unnecessarily triggers deletion. The draft notes already report this conflict in historical differential data. Current `age.rs:627-630` records the initial tier and follows corrections, so removing a false correction can leave a valid higher tier.

Smallest plan fix: amend the differential acceptance in the task graph and regenerate its prompt: permit a stop to become None when its only age candidate is a listed non-age tail; also permit Under13 to become Under18 when the invalid lower candidate is removed but a valid 13–17 claim remains (explicitly AGE2-042 and its equivalent scrubbed/prefix cases). No new None-to-stop change, no relaxation of genuine child evidence. Preserve the expected U18 test.

### T934-2 — RED — kinds 2 and 5: V027 is already a passing None control, not a retained stop

Evidence:
- `kit/prompts/T934.md:9`: “A row whose tail matches no listed form (for example ... v015, v025, v027) stays stopped as on main”.
- `app/intake/src/tests/age_stop_review_false_stops.rs:322`, test `td_int_61_v027`: `"I'm 12 years and 3 months into this remodel" => NO;`.
- `docs/handoff/drafts/T919-VECTORS/T919-vectors.csv:28`: `V027,3,binding control,I'm 12 years and 3 months into this remodel,None,None,not executed`.
- `docs/handoff/drafts/STAGE6-A/NOTES-T934.md.txt:25`: “v027 ... is None on main and stays None.”

Why: enforcing the erroneous example in the goal would require changing behavior that is pinned as None by the existing owned test and would create a new stop, violating the differential requirement. This is a plan/test conflict, not an unowned test conflict. Do not conflate V027 (digit `3`) with V025 (`three`); CSV :26 and draft notes :23-25 distinguish them.

Smallest plan fix: remove V027 from the retained-stop examples; explicitly preserve its existing None classification. Clarify that no new exceptions are added outside the closed list, but preexisting None controls remain None. No extra file ownership.

### T934-3 — MINOR — kinds 4 and 5: stale documentation hunks and occupied invariant number

Evidence:
- `docs/handoff/drafts/STAGE6-A/T934.patch.txt:6-12` expects old separate ZIP/close and correction guide bullets and introduces `(never 75)`.
- `app/intake/CLAUDE.md:40-43` now consolidates those bullets and refers to `(never 115)` through `(never 122)`; `:52-54` ends with the age-session and paused-line notes followed by `## Detail`.
- `docs/handoff/drafts/STAGE6-A/T934.patch.txt:26-31` appends new notes at the old end of the file, again labeling the invariant `(never 75)`.
- `app/intake/NOTES.md:485`: `(never 75) The page age stop changes nothing for another contact or her wrong session ...`; `:591` already uses `(never 131)`; `:601` is a later T906 entry.

Why: direct patch application fails in `app/intake/CLAUDE.md` and the final `app/intake/NOTES.md` hunk. Reusing 75 would ambiguously link a new invariant to a different existing rule. The Rust and test hunks independently pass patch-context checks. Both docs are shared and the draft is a starting point, so no ownership change is needed.

Smallest plan fix: refresh those two shared documentation hunks, retaining all later notes. Edit the original false invariant at `NOTES.md:474` (“and no stop of main is lost”) in place as needed; append the new rule and build note at the current end with a verified unused invariant identifier (or use a named reference). Refresh the guide's cross-reference. `docs/decisions.md` is not present, so reserve/confirm the decision identifier on the actual branch rather than trusting the draft's D-6508.

### T934 — negative findings and checks

**Callers and unowned tests (kinds 1–2).** Public entry remains `app/intake/src/age.rs:210` `pub fn age_stop(words: &str) -> Option<AgeStop>`. No public enum or function signature change. Calls appear in `app/intake/src/conversation.rs:416`, `web_chat.rs:401,469,529,821,996,1105`, `web_dispatch.rs:1068,1281`, `replies.rs:208,262,581,654`; they branch on the existing tiers. They will intentionally inherit the corrected classifications without code edits. Existing tests `app/intake/src/tests/conversation.rs:321-346` (`td_int_20_age_rules`) pin simple ages, school, third-party age and the already-accepted "I'm 15 minutes away"; those aren't newly invalidated by the draft's candidate-only additions. `app/intake/src/tests/age_stop_forms.rs:252,256,271,278,282-283,292,295,305,310-311,346,349,351-352` includes old accepted duration/comparison controls and independent child claims; nothing in the added guard converts None to a stop. `tests/integration/tests/under_13_purge_sender.rs:544-560` pins HELP/STOP and "help, I'm 12", not a closed non-age tail. Reviewed age-stop-related test references across integration, server, e2e, a11y and privacy. The e2e disclosure assertion at `tests/e2e/web_chat.spec.ts:125` is unchanged by classification. The scrub-only test at `app/privacy/src/tests/scrub_age_words.rs:137,176-182` pins preserved text, not the detector result. No confirmed unowned test that requires an assertion edit from this change. This is a static assessment, not an executed suite.

**T919 vectors.** Existing owned `age_stop_review_false_stops.rs:308-349` includes V010–V062 (with some deliberately omitted pending controls); round-3 child cases at :339-349 match the draft's contrast. In `age_stop_review_missed.rs:156-160`, `KEPT_UNTIL_T919` contains AGE2-017 and three other stop controls. Patch :326-331 changes only AGE2-017 to NO, leaving three stops. This is an explicit exception in prompt :9, not a new ownership gap. T934's acceptance should read “every genuine stop pin” with AGE2-017's explicit exception, not be interpreted to forbid the named repair. The draft inserts matching closed-tail checks at patch :77,95,104 into existing `age.rs:486,592,636`. No migration or changed schema.

**Ordering (kind 3).** T934 has 834 transitive ancestors. All overlapping explicit owners precede T934: T898 and T912 (`age.rs`), T918 (`age.rs` and `age_stop_review_missed.rs`), T919 (`age.rs` and `age_stop_review_false_stops.rs`). T912 and T919 are direct dependencies. No unordered overlap found. Both the supplied Rust source and the required vector files exist. No missing future dependency established. Highest migration filename in supplied tree is `migrations/0225_licensing_full_class.sql`; neither task proposes a migration, so numbering is not applicable.

**Draft compatibility and budgets (kinds 4, 6–7).** Checked `git apply --check --verbose --exclude=docs/decisions.md docs/handoff/drafts/STAGE6-A/T934.patch.txt`: only the documentation hunks detailed in T934-3 fail; all three Rust-owned paths pass. Draft uses local token helpers `Text::phrase` (`age.rs:287`), `Text::longest` (`:303`), `skip_seps` (`:936`), and `number` (`:651`) without changing public APIs. Gross owned changed lines: 222 (147+5, 64+1, 3+2); comfortably under 600 even before test exemption. Gross all-file changes 228. No new crate dependencies, SQL, migration, external I/O or e2e/a11y fake contact data. No function necessarily exceeds 50 lines as a result of this draft. No required fixture blocked on a new API was established.

**Security and product judgment (not counted as a plan gap).** The explicit punctuation exception has a real child-safety tradeoff. `T934.patch.txt:121-124` returns true immediately after an `away` followed by a sentence-ending mark, and `NOTES-T934.md.txt:38` explicitly acknowledges that `I'm 12, minutes away. I'm home alone` now returns None. The current goal :9 expressly allows `. ? !`, so the behavior is authorized by the plan; it is not a hidden ownership gap. Nevertheless an ambiguous age statement can lose its stop before a subsequent safety-relevant sentence. Ask the designated child-safety reviewer to resolve this before release; if the owner chooses text-end-only, amend the locked goal/TD and the owned away-period test (`T934.patch.txt:276`), then rerun differential and all stop pins. Do not silently change the requirement or label this a proven production bypass on the basis of a historical draft run.

## Can't tell / scope limits

- Can't tell (not in the snapshot: `docs/decisions.md`, `BUILD_BRIEF.md`): full decision text, reserved decision number, complete governing brief, whether the exact port-443 wording was separately ruled on. Used the supplied prompt excerpts and specifications.
- Can't tell (not in the snapshot: `scripts/`, `runner/`, `.github/`, `stand_ins/`, `twin/`, `.sqlx/`, `kit/layers.json`): runner rules, whether NOTES sharing gate is active, cargo-deny configuration and actual result, PII/secret gates, SQLx offline compilation, real stand-in key guard and full smoke/CI/Ally/Twin results. The prompt permits the normal shared edits conditionally; verify at claim time.
- Can't tell (not in the runtime: Cargo/Rust toolchain, PostgreSQL 16 test environment): compilation, clippy, workspace tests, Playwright, actual runtime classification/differential and secret redaction. No supplied code executed. Patch-context checks and dependency analysis are fresh; cited draft test runs are historical, not independently reproduced. The original 22k-row differential result files referenced at `NOTES-T934.md.txt:33` are not in the archive at those paths. T934 privacy/DB tests were not run in the cited notes (:34); T298's DB-backed AI checks were not completed (NOTES-T298 :13).
- This archive contains 1,861 files (1,208 Rust files); this is a targeted, static plan-gap review, not an exhaustive production penetration test or a full line-by-line audit of the entire repository. Searched code and test references, inspected relevant implementations and drafts, compared task graph, and checked patch application. No blanket claim of absence of vulnerabilities or all test failures. No scanner output set supplied for comprehensive false-positive adjudication. No plan files altered.
