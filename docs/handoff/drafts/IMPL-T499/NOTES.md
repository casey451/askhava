# T499 draft: notes

**Base:** `acf1d45` (`acf1d45b7d3494b81a61ca1187e79b6926532ab6`, origin/main).

**To apply on a branch from that base:**
1. Copy `out/check_doc_compaction.py.txt` to `scripts/check_doc_compaction.py`.
2. Copy `out/test_check_doc_compaction.py.txt` to `tests/test_check_doc_compaction.py`.
3. Run `git apply ci_and_code_docs.patch.txt` (from `out/`).
4. Then run `python3 scripts/check_plan_lock.py --write` and add a `docs/decisions.md` entry (see below).

Base: `acf1d45b7d3494b81a61ca1187e79b6926532ab6` (origin/main). Patch: `T499.patch.txt` (`git diff HEAD` with the new files added as intent-to-add). It reverse-applies cleanly to the worktree. Nothing was committed or pushed.

## Files and changed lines (budget: 600)

| file | +lines |
|---|---|
| scripts/check_doc_compaction.py | 439 |
| tests/test_check_doc_compaction.py | 304 |
| .github/workflows/ci.yml | 7 |
| docs/code-docs.md | 9 |
| **total** | **759** (final trim; hard cap 800; 798, 777, 770, 789, 805, 784, 707 earlier) |

I did not trim further, because every test left is either a goal case or a mutation-killing case. Budget overrun is a goal point I could not meet: see "Open points".

Not in the patch, because the attempt must do these itself on its branch: run `python3 scripts/check_plan_lock.py --write` (docs/code-docs.md changed, and the new script is new in the `scripts/*.py` glob), add a `docs/decisions.md` entry at the end, and add a `docs/architecture.md` note if needed. Until the lock is rewritten, `tests/test_check_plan_lock.py::test_real_repository_lock_matches` fails.

## Design (schema in the script docstring)

- The map keys are `base`, `removed` (a list of `{path, sha256, targets}`), `moves` and `left`. Any other key, a repeated key, or a missing `base` fails.
- **Named paths** are entry paths, their target paths, and the moves keys and values. A map that names nothing fails.
- **"Now" is HEAD's git objects**, not the working tree. Every read goes through `ls-tree` on each path prefix, so:
  - a symlink is never followed;
  - a symlink on any part of the path fails, and so does a non-blob;
  - a missing path returns None;
  - any other git error raises.
- **Removed lines** are counted per file: base lines minus current lines, as multisets.
  - This applies to every named path except a move's old path, which includes target files. A target file that loses lines must list those lines too (this closes the "silently shrink the NOTES.md you moved facts into" loophole).
  - An entry's line must have been removed since the check base or since the map's recorded base. The recorded-base case is what makes a retry branch that merged main pass when main removed the same line.
  - Identical lines: the number of entries must be at most the number of removed copies. The targets of all those entries together must be at least that number.
- **When an entry passes.** A blank line passes. So does a line that appears byte for byte in any one target range. Otherwise:
  - the targets must cover at most 20 lines in total, so a single target such as `1-999` cannot turn the check into "anywhere in the file";
  - every fact token must be found as a whole word (word, `/` and decimal-part edges);
  - a line with no tokens needs one range that shares at least 60% of its content words.
- **Citations.** One `git grep` over HEAD, excluding `docs/decisions.md` and `docs/handoff/drafts`.
  - Only backticked `path:N` and `path:N-M` citations are matched. Paths are compared case-insensitively against the named paths.
  - Lines are compared at the base and now. Moves are mapped both ways for (h). A line missing on both sides is equal, and the range is clamped so stale citations pass.
- **`--ci`:**
  - The base is HEAD^1 when HEAD is origin/main; otherwise it is `merge-base origin/main HEAD`, deepened if that is missing.
  - Maps come from `diff --no-renames --diff-filter=AMT` with `:(icase)docs/reviews/doc-maps/`. If none changed, the step prints "skipped".
  - The recorded base must be in history (deepened with `fetch --unshallow`), and it must be an ancestor of the check base, which in turn must be an ancestor of HEAD.
  - The fetch URL is the "Fetch main" step's `x-access-token` URL when both `GH_TOKEN` and `GITHUB_REPOSITORY` are set (host from `GITHUB_SERVER_URL`); otherwise it is the `origin` remote.
  - Every printed line and every git error goes through `redact()`, and the command line is never printed.
- **Ci step.** It sits in the Checks job right after "Commit-range scan (gitleaks)", far below the line-32 `[profile.dev]` comment, and after "Fetch main". It has no `if:`. It passes `GH_TOKEN` in its env and its only command is `python3 scripts/check_doc_compaction.py --ci`.

## Test results (run in /tmp/claude-0/wt-t499)

- `python3 -m pytest tests/test_check_doc_compaction.py -q -p no:cacheprovider`: **65 passed** (about 22 s; after review round 2).
- `python3 -m pytest tests/test_ci_workflow.py -q`: **85 passed**.
- `python3 scripts/check_code_docs.py`: 0 problems.
- `ruff check --line-length 120 --select E,F,W,B,UP,SIM` on both new files: clean. `ci.yml` runs no ruff; the repo has no ruff config, and the user-level config's RUF100 flags `# noqa: E402`, which matches repo style in `tests/test_split_arch_notes.py`.
- Full `python3 -m pytest tests` (lock test deselected): 6784 passed, 7 failed. The 7 failures are all caused by this sandbox's environment:
  - `test_ci_proven` train tip: the git config has `credential.interactive`;
  - 6 cases of `test_prehandin` Ally: `rm: command not found` under that test's PATH.
  - None of them touch these files.
- Smoke and prehandin were **not run** (draft only).

## Mutation checks

All run with `/tmp/claude-0/t499-draft/mutate.py`, which applies each mutant, runs the selected tests and restores the file. **38 mutants, all killed** (28 from the first round, 9 from review round 1, 1 from review round 2). "Killed" means at least one test failed; exit code 5 (no tests selected) is counted as not killed.

- **D-7190 points:**
  - (a) number regex back to `\d+`;
  - (b) dropped `--no-renames` (the test map is multi-line so git really detects the rename);
  - (c) base regex loosened;
  - (d) git error treated as missing, and the "exists neither" check removed;
  - (e) the banned-directory check removed, and the map-itself check removed;
  - (f) `redact` made a no-op (a fake `git` on PATH echoes the token URL in its fetch error);
  - (g) symlink check removed;
  - (h) move citation reading the base text from the new path.
- **CI base rules:** the merge-base mutant, the on-main mutant, the deepen no-op, and the recorded-base excuse.
- **Fact checks:** in-range test removed, decimal edge, word share set to 0, span cap, "not removed", copy coverage, unlisted line, duplicate keys, bounds, path cleaning, citation scan, citation excludes, target-file removals, move bytes.

## Loopholes considered

| loophole | outcome |
|---|---|
| Target out of file bounds, start > end, `:0` | Fail, tested |
| Overlapping ranges | Harmless (union; overlap counts twice toward the 20-line cap) |
| One huge range ("anywhere in file") | 20-line total cap, tested |
| `..`, absolute, `./`, `//`, backslash, NUL | `clean()`, tested |
| Case tricks (`Docs/B.md`, `DOCS/reviews/Doc-Maps/`) | Git paths are case-sensitive, so these become "exists neither". Banned directories are compared casefolded. The CI map pathspec is `icase`. Tested |
| Repeated JSON keys | `object_pairs_hook`, tested |
| Entries for a file the map doesn't name | Impossible by schema (an entry's path is named); entries for lines not removed fail, tested |
| Map naming no file | Fail, tested |
| Non-UTF-8 map or doc | Fail, tested |
| CRLF | Lines are compared raw (`\r` kept), tokens still checked, moves compared by blob id. No loophole; no test |
| Fact moved into a target file that silently loses its own lines | Target files are checked too, tested |
| Move into an existing file (overwrite) | The new path's base lines must be listed, tested |
| Moved path also listed as entries | Fail, tested |
| Symlinked directory or file | Fail, tested (g) |
| Submodule or directory as a target | Fail (`not a regular file`); not separately tested |
| Stale citation past the end of a file | Passes; the fixture cites `docs/a.md:40-44` in every test. Not mutation-tested, because the clamp and the None == None comparison are the same behavior |
| Token as a substring (`D-3892` in `D-38920`, `4` in `4.5`) | Edges, tested |

## Open points

1. **Line budget.** The total is 759 lines, under the plan's 800 cap (the prompt's own budget says 600). Either the plan accepts it, or the tests are merged further at some cost to readability.
2. **Unnamed files.** A compaction that edits a file the map does not name at all (not as an entry, target or move) is not checked. This cannot be enforced without banning edits to shared docs. The writing standard ("a map names every crate `CLAUDE.md` it changes") is the mitigation. A PR that compacts and carries no map is likewise not checked.
3. **Token presence is not semantics.** A negation can move within a range (for example "must not X" becoming "must X; not Y") and still pass.
4. **Citation rule for new targets.** Citations of a target file that is new at the base count as "changed" (the base side is missing and the now side present). This literal reading of D-6751 makes a new backticked citation of a new target fail, which D-6770 forbids anyway.
5. **"Now" means HEAD.** A worker must commit before running `--map`; the docstring says so.

## Review round 1

The reviewer's reproductions (`/tmp/claude-0/t499-review/exp.py` and `exp2.py`) run against a copy of the script. I reran them against the fixed script through a copy in `/tmp/claude-0/t499-draft/rerun/`:

- E1 (both cases), E2, E3 and E7 now fail, as they should.
- E4 (form feed) and E5 with the updated citation now pass.
- E5 with the citation left at `docs/a.md:5` still fails.

After this round: both suites are green (64 and 85 tests), ruff is clean, `check_code_docs` reports 0 problems, all 37 mutants are killed, and the longest function is 21 lines.

| finding | verdict and fix | test (fails without the fix: mutant killed) |
|---|---|---|
| F1: a move whose old path still exists skips that file | Real. The move's old path must exist at the base and be **gone now**, else the check fails (`path_problems`). The existing overwrite case in `test_a_bad_map_fails` now deletes `docs/c.md` | `test_a_move_whose_old_path_stays_fails` |
| F2: a crate-guide split with an updated citation fails falsely | Real. New `moved_lines()`: each `(path, n)` whose line now is byte-identical to a listed removed line, with an entry target covering n. `cited_problem()` accepts a changed cited line only at such a place. A citation left on the old place, or a target line whose text drifted, still fails | `test_a_citation_may_follow_its_line_to_where_the_map_moved_it` (3 cases: updated passes; left at the old place fails; drifted fails) |
| F3: short forms `:N` are not checked | Real. `CITATION` allows an empty path, and the last path on the same line carries forward. A short form only counts on a line that also holds a full citation (git grep still needs one) | `test_a_short_citation_takes_the_last_path_on_its_line` |
| F4: contracted negations | Real. `negations()` spells n't (straight or curly apostrophe) and cannot with "not", in both the old line and the target text. `none`, `nor` and `without` join the fact words | `test_a_dropped_contracted_negation_fails` (don't, cannot and without dropped all fail; "don’t" to "do not" passes) |
| F5: a number inside an ID counts | Real. A number is not extracted after `letter-`, and the in-range search ignores a number after `letter-`. `3-5` still yields 5 | `test_each_fact_token_must_be_inside_the_target_range` (new case: `D-4`) |
| F6: a form feed or U+2028 in a citing line crashes | Real. The citation scan splits on `"\n"` only and skips empty records | The `CITES` fixture now holds `\x0c` and `\u2028`, so every test covers it (that mutant fails 45 tests) |
| F7: whole-line shortcut untested | Real gap. Test added | `test_a_whole_line_in_a_long_target_passes` |

## Review round 2

Repro repos are in `/tmp/claude-0/t499-review2/r1` and `r2`. Against the fixed script, both fail: r1 now fails as F1 requires, and r2 fails as described under F2.

After this round: 65 and 85 tests pass, ruff is clean, `check_code_docs` reports 0 problems, and all 38 mutants are killed.

**F1 (fixed): the round-1 F2 exemption accepted an untouched citation.** It allowed a cited line that now holds a listed removed line byte for byte, without asking whether the citation itself was new.
- Fix: the exemption now applies only when the citing line is new in this change. New `is_old_line()` checks whether the citing line stood, byte for byte, in its own file at the base. A file that cannot be read counts as old, so there is no exemption.
- An untouched citation therefore still sees the drift, while a moved-and-recited citation still passes.
- Test: `test_an_untouched_citation_of_a_line_a_move_took_over_fails` (mutant "R2 F1 new citation only" is killed). `test_a_citation_may_follow_its_line_to_where_the_map_moved_it` still passes.

**F2 (open plan question, no code change): lines that only shift.**
- When lines above a cited line are deleted in the same file, the cited line only shifts. A shifted line is not a removed line, so the map cannot list it, and the citation fails whether or not it is updated.
- Consequence: `docs/architecture.md` and any cited crate `CLAUDE.md` can be compacted only below their last cited line, unless the plan does one of these:
  - (a) allows a new citation whose cited text now equals the text at its old line number at the base, matched by the content of the citing line's base version (a "re-pointed citation" rule);
  - (b) has compaction tasks drop backticked line citations of the files they compact first, the plain-text naming that D-6770 asks of plans;
  - (c) accepts the restriction.

**F3 (open plan question, no code change): any file existing now is a valid target.** A fact could be moved byte for byte into a new dump file that nobody reads.
- A script cannot tell an "upkeep document" from any other file without a list.
- Possible plan rules:
  - targets limited to files that existed at the base, or to an allow-list (crate `CLAUDE.md`/`NOTES.md`, `docs/*.md` minus reviews and handoff);
  - every new target file named in the map's PR description and in `docs/README.md`.
- The reviewer checklist for T507 to T514 can cover this meanwhile.

## Trim to the 800-line cap

Two tests became cases of `test_a_bad_map_fails` with the same scenarios and assertions: "entry for a line not removed" and "move whose old path stays" (review F1). That test's good-map control now expects failure only when the case rewrites `docs/b.md`. I also merged `write_map` into `check` and tightened `commit` and the fixture.

No test case was dropped and no check was weakened: the suite still passes 65 tests and all 38 mutants are killed.

## Review round 3 (the runner's reviewer, T499 attempt 5, D-7196)

After this round: the compaction tests pass 72 and the workflow tests 85. ruff (120 columns) is clean, `check_code_docs` reports 0 problems, all 41 mutants are killed (log in `mutate.log`), and the longest function is 21 lines.

**The token rule is rewritten so one rule both extracts and searches.** `plain_tokens()` yields paths with file names, IDs, numbers as whole words and the modal words, and drops only a number lying inside an ID match (a span filter). A range holds a plain token when `plain_tokens(range)` yields it too. That is set membership, so extraction and search cannot disagree. Backticked or quoted phrases keep the edge search in `found()`.

**F1 (number in a non-ID with a dash, such as PostgreSQL-16).**
- Fix: the `(?<![A-Za-z]-)` lookbehind is gone, and only the span filter for numbers inside an ID remains, so `D-4` still does not hold a `4`.
- Tests: `test_a_reworded_line_keeps_each_token_by_one_rule`: PostgreSQL-16 to 15 fails, PostgreSQL-16 reworded passes.
- Mutant: "R3 F1 dash lookbehind".

**F2 (a modal word inside a path, such as before-launch.md).**
- Fix: membership by the same rule, so a word, ID, file name or number inside a path is found the same way it was extracted. An in-path filter is no longer needed: that mutant would be unkillable, so it was not added.
- Tests: the same parametrized test, with the before-launch case and the `docs/spec/rules.md, docs/FEE-039.md, docs/v2/x.md` case. The second case was a real false failure under the old rules: a file name inside a path was searched with a `/` edge.
- Mutant: "R3 F2 one rule" (7 cases fail).

**F3 (HEAD^1 unreadable on main gave a skip).**
- Fix: new `need()` returns a commit, deepening a shallow checkout first, else fails ("... is not in the history, even unshallowed"). It is used for HEAD^1 on main, `origin/main`, the map's base and `--base`. `run_ci` no longer skips on a missing base.
- Test: `test_ci_on_main_checks_the_merged_map_then_skips` first runs `--ci` on the fixture's root commit with origin/main=HEAD and expects the error.
- Mutants: "R3 F3 no parent fails", "ci on main".

**Extra pass: other extraction and search inconsistencies.**
- **Phrases were taken from the raw line but searched in the negation-normalised range text,** so `"don't call"` kept verbatim failed. Fixed: phrases are taken from the normalised line. Test: the `Reply "don't call"` case. Mutant: "R3 phrase negations".
- **The phrase edge** had no killing case before. Test: the `` `len` `` versus `` `maxlen` `` case. Mutant: "phrase edge".

Other overlaps were checked by reasoning; each is now extracted and searched the same way:
- a number inside an ID: filtered on both sides;
- an ID inside a path: both kinds yielded on both sides;
- a keyword inside backticks;
- decimals;
- URLs: no path token either side;
- `path:N` endings;
- `x86_64`.

**Compaction, with no case or check dropped:**
- The number-word and contracted-negation tests merged into one parametrized test.
- The no-parent check went into the on-main test.
- Helpers were tightened: `removed()`, `negations()` and `need()` replace `have_commit()` and the origin/main and `--base` lookups.
- The docstring was rewrapped and now also states the moved-path, new-citation, `:N` and negation rules.

## Review round 4 (the coordinator's round 6; probes in `/tmp/claude-0/t499-review3/p2.py` to `p4.py`)

I reran the probes against a copy of the fixed script in `/tmp/claude-0/t499-draft/rerun3/`. They now fail as intended: the reworded citing line, the moved or renamed citing file, the URL change and the $25 to $75 change.

After this round: the compaction tests pass 78 and the workflow tests 85. ruff (120 columns) is clean, `check_code_docs` reports 0 problems, all 44 mutants are killed (`mutate.log`), and the longest function is 21 lines.

**F1 (a reworded or renamed citing line counted as new).**
- Fix: `is_old_line` is gone. A new generator `citations(repo, commit)` yields (citing file, line, cited path, span, text), with the same pattern, exclusions and `:N` carry at any commit.
- `citation_problems` collects every casefolded (path, span) cited at the base. It allows the moved-line exception only for a citation whose (path, span) was cited nowhere at the base.
- Tests: `test_an_old_citation_of_a_line_a_move_took_over_fails`, three cases (untouched, reworded, citing file renamed). The F2 "follow its line" test still passes.
- Mutant: "R4 F1 base citations" (3 failures).

**F2 (numbers compared as a set).**
- Fix: `plain_tokens` returns a `Counter`. A bare number or amount (`[\d.,:]+`) counts per use. URLs, paths, IDs, words and number-words such as `T060` or `8am` count once, so dropping a repeated tag does not fail falsely.
- Tests: three new cases in `test_a_reworded_line_keeps_each_token_by_one_rule`: 8 a.m. to 8 p.m. becoming 9 p.m. fails, `$25 ... $25` becoming `$75` fails, `T060 and T060` becoming `T060` passes.
- Mutants: "R4 F2 counts", "R4 F2 ids as set".

**F3 (URLs yielded no token).**
- Fix: a `URL` token, `https?://...` with trailing punctuation stripped, extracted and searched by the same rule.
- Test: `https://example.test/terms` becoming `/privacy` fails (same test).
- Mutant: "R4 F3 urls".

**F4 (open, no code change): train refs.** On a `claude/train/*` ref the merge base to HEAD diff carries two tasks' changes. If the other car edits a line, or a cited line, in a file this map names, that change is unlisted and the train tip turns red. Options for the plan:
- skip the step on train refs, as `ci.yml` does for the plan lock and change rules (`TRAIN_IF`; `tests/test_ci_workflow.py` would need its train-ref count updated);
- run each car's map against that car's own head;
- accept that two cars touching the same compacted file do not train together.

The docstring now states the URL and per-use number rules and the "cited nowhere at the base" exception.

## Review round 5 (the coordinator's round 7; repros in `/tmp/claude-0/t499-review4/`)

I ran the fixed script against the r-* repos:
- r-ampm, r-dollar, r-words, r-bare, r-unnamed and r-nothing now fail.
- r-ampm2 passes, as it should: "8 a.m. to 8 p.m." becoming "8am-8pm" keeps both times in order.

After this round: the compaction tests pass 87 and the workflow tests 85. ruff (120 columns) is clean, `check_code_docs` reports 0 problems, all 49 mutants are killed (`mutate.log`), and the longest function is 21 lines.

**F1 (number words).**
- Fix: `NUMWORD` (zero to twenty, hundred, thousand, once, twice, half, first to tenth). These are counted, in order, with the bare numbers.
- Tests (`test_a_reworded_line_keeps_each_token_by_one_rule`): "Only for four reasons." becoming "five" fails; "Exactly two apply." reworded passes.
- Mutant: "R5 F1 number words".

**F2 (a file the map does not name loses lines).**
- Fix: `unnamed_problems()`. Any `app/*/CLAUDE.md` or `app/*/NOTES.md` that lost lines between the check base and HEAD, and that the map does not name, fails with "lost lines, but the map does not name it; name it".
- **I restricted it to crate guides and notes, not `docs/**/*.md`.** The broader scope breaks ordinary edits in the same change. Updating a backticked citation in a doc (the F2 "follow its line" case) removes the citing line, and naming that file does not help, because the old citation's path token is gone.
- Test: a new `test_a_bad_map_fails` case (fixture `app/x/CLAUDE.md`).
- Mutant: "R5 F2 unnamed files".

**F3 (bare-name citations).**
- Fix: a cited path with no `/` cites every named path with that base name, casefolded.
- Test: `test_a_short_citation_takes_the_last_path_on_its_line`, new case `` `a.md:4` ``.
- Mutant: "R5 F3 bare names".

**F4 (units).**
- `negations()` now also spells "8 a.m." / "8 am" as `8am` (likewise pm).
- `NUMBER` takes a leading `$` and a trailing `%`.
- Counted numbers must appear in the target ranges **in order** (a subsequence), which also enforces counts.
- Tests (same parametrized test): the swap "8 a.m. to 8 p.m." to "8 p.m. to 8 a.m." fails; "$25" to "25 cents" fails; "8 a.m." to "8am" passes; "Per D-3892 after 4 days" to "Per D-3892, D-4 after days" fails (makes the number-in-ID mutant killable again).
- Mutants: "R5 F4 a.m. units", "R5 F4 dollar", "R5 F4 order and count".

**Extra (r-nothing):** "nothing", "nobody" and "neither" are modal negation words now ("writes nothing" becoming "writes the row" fails). Test: the `No: nothing.` case. Mutant: "R5 nothing".

## Scope and accepted limits

**What the check compares, for an entry whose line is neither blank nor present whole in a target.** The old line and the joined target text are both normalised the same way: n't and cannot become "not", and "8 a.m." becomes "8am". Then:

- **Compared as a set** (each must appear at least once in the targets, by the same extraction rule):
  - URLs (`https?://…`, trailing punctuation stripped);
  - paths (`a/b…`) and file names (`x.md`, `.rs`, `.py`, `.json`, `.yml`, `.toml`, `.sql`, `.ts`, `.sh`, `.txt`, `.html`);
  - IDs (`[A-Z][A-Z0-9]*(-[A-Z0-9]+)*-\d+`: requirement, TD- and D- IDs);
  - words with a digit that are not bare amounts (`T060`, `2nd`, `10MB`, `24h`, `x86_64`; a number inside an ID match is ignored);
  - modal words, case-insensitive: never, neither, not, no, none, nor, nothing, nobody, without, only, must, may, unless, except, before, after.
- **Compared as an ordered, counted subsequence** (the line's sequence must appear in order within the targets' sequence):
  - bare numbers and amounts (`[\d.,:]+`, with optional `$`, `%`, am/pm), for example `25`, `$1,200.50`, `40%`, `8am`, `1.5`;
  - number words: zero to twenty, hundred, thousand, once, twice, half, first to tenth.
- **Searched as text** (no letter, digit, `_` or `/` beside them): backticked and quoted phrases (`"…"` and `“…”`).
- **Shortcuts:** a blank line passes; a line found byte for byte in a target passes; a line with no token needs one target range sharing at least 60% of its content words (three or more letters, minus stopwords).
- **Target span:** at most 20 lines together for the token test.

**Known limits, accepted or for the plan to decide:**

1. **Line shifts inside a cited file.** Deleting lines above a backticked `path:N` citation of a named file fails even if the citation is updated: a line that only shifted cannot be listed. Cited files can only be compacted below their last cited line, unless citations are dropped first (D-6770 asks plans for plain-text line names).
2. **Any file existing now is a valid target** (but the map, `docs/reviews/doc-maps/` and `docs/handoff/drafts/`). Facts could be moved, byte for byte, into a new file nobody reads.
3. **Meaning-level rewording that keeps every token passes.** Examples: a clause or subject swapped; a negation moved to another verb on the same lines; "must X unless Y" becoming "must Y unless X"; a set token such as an ID or path moved to the wrong sentence within the target span.
4. **Train refs.** On `claude/train/*` the base-to-HEAD diff carries two tasks' changes. Another car's edit to a named file, or to a cited line of one, turns the train tip red. Options: skip on train refs, as `TRAIN_IF` does for the plan lock; check per car; or keep compactions out of shared trains.
5. **Unnamed files are checked only for `app/*/CLAUDE.md` and `app/*/NOTES.md`.**
   - A compaction of `docs/*.md` (architecture, README, test-design) that the map does not name is not checked.
   - A changed citing line inside a crate guide or notes file must itself be named, and its old path token must survive, or it fails. A compaction should drop backticked citations of the files it compacts before compacting.
6. **A change that carries no map is never checked.** The step runs only on maps the change adds or edits, so a compaction without a map is invisible.
7. **Number-word and digit forms are not equated.** "four" versus "4" fails. Reordering a line's numbers fails too, by design (F4); "8am-8pm" is fine.
8. **Bare-name citations** (`NOTES.md:130`) match every named path with that base name, so one meant for another crate's NOTES.md can false-fail when a NOTES.md is named.
9. **Common words.** "one" and "first" count as numbers, and "no" and "only" as modal words, so rewording that drops them fails. This is strict on purpose.
10. **The token check is lexical.** It cannot tell a moved fact from a coincidental token elsewhere in the 20-line target span.
11. **"Now" is the committed HEAD.** A worker must commit before `--map`.
12. **The `left` list is ignored.** D-6769 routes it; nothing checks that the routing happened.
13. **Exempt from the cited-line scan:** `docs/decisions.md` and `docs/handoff/drafts/`.

## Final trim (no behaviour change)

Nine single-scenario tests became rows of one table-driven test, `test_a_compaction`, with `CASES` and `REWORDED`:
- tokenless lines;
- tokens inside the range;
- reworded lines;
- the byte-identical move and its citation;
- the changed cited line;
- the citation that follows its moved line;
- short and bare-name citations;
- the whole line in a long target;
- old citations;
- the section with blank and repeated lines.

No case, mutant or check was dropped. The mutant selectors now point at `test_a_compaction`.

After the trim:
- The compaction tests pass 88, now that the section move counts as two cases; the workflow tests pass 85.
- ruff (120 columns) is clean and `check_code_docs` reports 0 problems.
- All 49 mutants are killed.
- `python3 scripts/pii_scan.py` reports 0 findings, 0 files skipped and 0 not allow-listed.

Output files in `out/`: the two `.txt` copies, `ci_and_code_docs.patch.txt` (which reverse-applies cleanly) and this `NOTES.md`.
