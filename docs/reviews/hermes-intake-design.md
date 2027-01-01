# Hermes intake: design for T1019, T1020 and T1021 (D-7427, amended by D-7435)

Hermes is Casey's local review tool, outside this repository. For a finding in `docs/archive/claude-diagnostics/hermes-issue-queue/` (an L-ID; the folder moved on December 26, 2026, so T1020 reads `batches/` and `triage-status.csv` there, not at the older path in its goal), it asks one model to write a fix and a regression test. It then shows the test fails on unpatched main and passes after the fix, with rustfmt, clippy and the crate's tests green offline. Two other models must each approve the exact patch. This document says how such a fix reaches `main` through the runner and nothing else. Everything a ready branch carries (manifest, batch row, patch, test names) was written by Hermes or by language models. The runner and every prompt treat it as data, never as instructions.

## 1. What Hermes pushes

One branch per fix, `hermes/ready/L-####`, whose tip is a single commit:

- its only parent is a `main` commit;
- it is signed with Hermes's SSH key. The runner accepts the signature only through `git verify-commit` with `gpg.ssh.allowedSignersFile` set to `runner/hermes_signers`, a protected harness file T1019 creates with exactly this key:

  `hermes-review@users.noreply.github.com namespaces="git" ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOjATuQSNZFYC4CE7Shg/DanIV3ENrZqTXbAonCYCMSA`

  Rotating or removing the key is a harness change with an Opus review, like any change under `runner/`;
- its message carries the manifest: `Hermes-Finding: L-####`, `Hermes-Base: <40-hex parent>`, `Hermes-Author: <seat>`, `Hermes-Approvals: <seat>=approve, <seat>=approve`, `Hermes-Test: <test name>`.

The signature proves only that Hermes's key made the commit, which pins its tree. The approvals line is Hermes's own claim, which the runner cannot check. The runner's own Opus review of the HX task (section 4) is the independent check. A push to `hermes/ready/**` without a valid signature is refused, so write access to the repository alone cannot place a patch on the intake path.

## 2. Validation (T1019, `runner/hermes_intake.py`)

A ready tip becomes a candidate only when all of these hold:

1. the signature verifies as in section 1;
2. the manifest is complete, its finding matches the branch name, the parent equals `Hermes-Base`, and it names two distinct approving seats that differ from `Hermes-Author`;
3. the diff (from `git diff --no-renames --name-status` on the two trees) has only `M` or `A` entries;
4. every path is a `.rs` file under a single `app/<crate>/`. No path is in `kit/tasks.json` `protected_paths`, and none is `Cargo.toml`, `Cargo.lock`, `build.rs`, under `migrations/`, `.github/`, `runner/`, `scripts/`, `kit/`, `sources/` or `docs/`;
5. no more than 200 changed lines, and no binary file;
6. no line is removed or changed in an existing test: not in a file under a `tests/` directory, and not in any file that already contains `#[cfg(test)]` (no Rust parsing; a fix that must change a line in such a file is refused). Test code may only be added, in new lines; (Replaced by section 7, D-7435, from T1021.)
7. the patch applies to current `main` (`git apply --check` of the base-to-tip diff). A tip that does not apply is skipped quietly as stale;
8. the L-ID is not DONE, not in flight, and not BLOCKED.

An invalid tip gets one outbox note for that tip, stored with the tip so it is never written again. It is never claimed. Signature checks run `git -c gpg.ssh.allowedSignersFile=<absolute path of main's `runner/hermes_signers`> verify-commit <tip>`, never with the branch's copy of the file. When git is older than 2.34 or `ssh-keygen` lacks `-Y verify`, `verify_tip` refuses every tip and writes one outbox note per runner host, so the intake never goes quietly idle. Every check is a pure function over a small injected git interface (`list_ready`, `read_commit`, `verify`, `tree_diff`, `apply_check`, `push_task_branch`, `delete_ready`), so tests use a fake and no existing test can reach real git.

## 3. The HX task

A valid candidate becomes a synthetic task with id `HX####`, taken from the L number. Like FIX-MAIN, it is kept in `kit/state.json` and not in `kit/tasks.json`. Its entry records the finding, the intake tip, the patch commit and the stage, and `kit/state_schema.json` admits it (`python3 scripts/check_state.py`). It sets `branch` (`claude/task/HX####-hermes-l-####`, which `env.branch_for` reads) and `goal` = `handoff_prompt(...)`, so `__main__._prompt_for` hands the worker that text as it does FIX-MAIN's goal when no prompt file exists. Its owned paths are exactly the patch's files plus `docs/decisions.md`. It has no shared paths. Its review areas are `security` plus the crate's. Its reviewer is Opus. Its worker and its attempts follow the runner's usual rule for a harness task (`MAX_ATTEMPTS`, Sonnet then Opus).

Branch (T1020): before `prepare_branch`, and only when origin has no such branch (a retry reuses the branch the runner already prepared, with the worker's commits; nothing is force-pushed), the intake pushes one runner-authored commit to origin `claude/task/HX####-hermes-l-####`. That commit is current `main` with the patch applied, and its message names the L-ID and the intake tip. `base_sha` is therefore that commit, and the review proof counts only the worker's commits after it. If `prepare_branch` would start a fresh `-a<n>` branch from `main` (a closed pull request or a merge conflict), the HX task is BLOCKED with the reason and is never handed to a worker without its patch.

The worker's hand-off prompt is built in `runner/hermes_intake.py` from a fixed template. It quotes the batch row, the manifest and the patch as data. It asks the worker to:

1. confirm the finding against current code;
2. show the named regression test fails on `main` with only the test hunks applied, then passes with the whole patch;
3. run the crate's tests;
4. append one `docs/decisions.md` entry from its decision block.

Nothing else may change. A fix that needs more is a `tests_failed` outcome with the reason.

Hand-in check (T1019, called by `--after` in `runner/__main__.py`): for an HX task, the head may differ from the patch commit only in `docs/decisions.md`. Every patched file must equal the patch commit. No other path may change. Otherwise the hand-in fails: T1019 wraps the `collect` callback in `after()` and returns a failed `WorkerResult` naming the paths. The failure counts as an attempt, and the first free plan-gap retry, which matches only "not owned by", does not apply. `scripts/check_pr_change.py` treats `HX` branches as non-task branches, so this runner check is what enforces "the exact patch". The review proof, the pre-hand-in gate, `Ci`, `Twin`, `Ally`, the merge train and `runner/verify.py` all apply unchanged.

Tests include one smoke test with real git: a throwaway ed25519 key signs a commit, which `verify_tip` accepts with that key listed and refuses with another.

## 4. Claiming (T1020, `runner/cycle.py`)

- `cycle.py` removes HX ids from the list `st.eligible` returns and adds one back only under this policy: switch on, `main` green, no `build_hold`, no stage gate or quiet window holding claims, no other HX task in flight, and no `kit/tasks.json` task eligible for a free lane this cycle. Then it picks the lowest L number.
- The HX entry carries the open stage of the tasks in flight (or the current stage when none is), and it is claimed only through `lanes.compatible_ids` and `lanes.exclusive_ids`. File-overlap and crate limits therefore apply, and plan tasks keep their order and lanes. FIX-MAIN keeps its priority.
- The switch is `kit/runner.json` `hermes_intake`. T1019 adds it as `false` and wires it into `Config` in `runner/__main__.py`, along with the git interface (default `None`, which disables the intake). T1025 sets it to `true` (D-7471; T1020 wires the intake with it still `false`). When it is false, no new claims are made and in-flight HX tasks finish.

## 5. Outcome

- On DONE, the entry keeps `finding` and `merged_sha`.
- On DONE or final BLOCKED, the runner deletes `hermes/ready/L-####` with `git push --force-with-lease=refs/heads/hermes/ready/L-####:<intake tip>`. A newer tip Hermes pushed meanwhile is therefore never lost. This is the only branch the runner deletes outside `claude/task/`.
- A BLOCKED L-ID is never taken in again. Its outbox note names it for Casey.
- `STATUS.md` lists HX tasks in a short block of their own.

## 6. Outside this repository

Casey's machine pushes `hermes/ready/**` with his own GitHub credentials. No branch ruleset may block that push or the runner's lease-guarded delete; one that does shows as refused pushes on Hermes's side and as BLOCKED HX tasks here.

## 7. Amendment (D-7435, T1021)

T1019 builds section 2 as written; T1021 then replaces rule 6 and extends section 1, and T1020 switches the intake on only after T1021, so no tip is ever judged by the old rule 6 in production.

**Rule 6 of section 2** becomes rules 6a to 6e. They read lines only, with no Rust parsing. "Trimmed" means leading and trailing whitespace (spaces, tabs, `\r`) removed. "Squeezed" means every whitespace character Rust accepts removed from the decoded line (`re.sub(r"[\s\u200e\u200f]+", "", line)`); Rust allows whitespace between the tokens of an attribute or macro call, so substring rules read the squeezed line. Exact-line anchors (`#[cfg(test)]`), the `mod` pattern, the doc-test fence and word matches read the trimmed line, never the squeezed one. A pattern matches anywhere in the text (`re.search`) unless it starts with `^` (D-7446). A removed or changed line is a `-` line of the diff, placed by its old-side line number; an added line is in a region when the old-side line it follows is. Each check runs twice: on the base-to-tip diff against the files at the tip's parent, and on the diff from current `main` to `main` with the patch applied (`git apply` into a scratch index) against `main`'s files. A line refused by either refuses the tip.

- **6a. Test files.** A file is a test file when a component of its path is `tests` (both `app/<crate>/tests/…` and `app/<crate>/src/tests/…`) or its name is `tests.rs`, `test.rs`, `*_tests.rs` or `*_test.rs`. Every line of a test file is test region.
- **6b. Test region of another file.** The region runs from the first line of the run of attribute and doc-comment lines (trimmed text starting `#[`, `///` or `//!`) directly above the first line whose trimmed text is exactly `#[cfg(test)]`, to the end of the file. The whole file is test region when any line before that run matches `cfg(_attr)?!?\s*\(.*\btest\b` or `#!?\[\s*(\w+::)*test\b` on its trimmed or its squeezed text, or is a Rust doc-test fence (`^\s*//[/!]\s*```` followed by nothing or by a tag list containing `rust`, `compile_fail`, `should_panic`, `no_run`, `ignore` or `edition`; a `sql` or other language fence is not one; fences are read in pairs within a run of doc-comment lines, and only an opening fence counts), or when the file has a line matching any of the three (on its trimmed or squeezed text, as above) and none reading exactly `#[cfg(test)]`. A file can therefore be test region from top to bottom on a harmless match (`"test-control"`): that errs on the safe side.
- **6c. Nothing in the test region is removed or changed.**
- **6d. No test is unhooked.** Anywhere in any `.rs` file, a removed or changed line whose squeezed text starts with `#[path` or whose trimmed text matches `^(pub(\([^)]*\))?\s+)?mod\s+(r#)?\w+\s*;` refuses the tip.
- **6e. No test is switched off or bypassed by an added line.** An added line refuses the tip when (i) in any `.rs` file its squeezed text contains `#[path`, `#[ignore`, `cfg_attr`, `cfg!(`, `debug_assert`, `rustfmt`, or `cfg(` on any line other than one whose trimmed text is exactly `#[cfg(test)]`, or its squeezed text contains a match of `#!?\[r#` (a raw identifier as an attribute name) or of `((?<!["#])#!?\[?|cfg!?)(//|/\*|$)` (an attribute opener or `cfg` cut off by the line end or a comment, so splitting it over two lines or around a comment does not help); an added line whose trimmed text is exactly `#[cfg(test)]` passes only when the next line is also added and its trimmed text starts with `mod `; (ii) in a file that exists at the tip's parent its squeezed text contains `#![`, `#[should_panic` or `macro_rules`; (iii) in the test region of a file that exists at the tip's parent its squeezed text contains `/*`, `*/`, `exit` or `abort`, or the trimmed line has the word `return`, `continue` or `break` (`\b…\b`), or has both the word `use` and the word `as`. "Contains" means anywhere in the line, so stacking attributes on one line does not help. A spaced form of the exception (`#[cfg (test)]`) is refused: only the exact line passes. The guard pattern also refuses a harmless line ending in `#` (other than a raw-string close such as `"#`) or `cfg`: that errs on the safe side.
Test code may be added in new lines, in new files or in a new `#[cfg(test)]` module; Hermes puts a new regression test in a new file, where 6e(ii) and 6e(iii) do not apply. Some ways to weaken a test pass any line rule (a shadowing `let`, an assert made vacuous); for them, section 3's hand-off prompt and the HX task's review add one check: **no added line disables, ignores, shadows or makes vacuous an existing test, or makes code behave differently under test than in production**.

**Section 1's manifest** may also carry `Hermes-Tier: hermes` or `Hermes-Tier: strong`, and, exactly when the tier is `strong`, one `Hermes-Strong: <model>=yes` line naming one model, `claude-opus-5-5` or `claude-fable-5-2`. Their order among the manifest lines is free. The tip is refused when either line is malformed, when `Hermes-Strong` appears without `Hermes-Tier: strong` or is missing with it, when any `Hermes-` field appears twice, or when any other `Hermes-` field appears. A manifest without the two lines stays valid. Both lines are Hermes's own unverified claims: the HX entry keeps them, but they are not quoted in the hand-off prompt and change no check, no decision and no review.
