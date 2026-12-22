# Switching the old name "Ask Hava" out before go-live

The product is Laftly. The old name survives as prose ("Ask Hava") in docs and as the internal
name `askhava` in code, settings, accounts and tooling. Casey asked on December 15, 2026 that it
be taken out of everything before go-live. This plan says what changes, in which order, and what
stays. Counts by file are in `old-brand-inventory.md`, written by
`python3 tests/docs/old_brand_inventory.py`.

**Status, December 22, 2026:** steps 1 to 3 are done. The sweep ran as one plan-change pull request (D-7603), not as task T1010. T1011 (step 4) is queued, and steps 5 and 6 are open.

## Tools

- **Inventory:** `python3 tests/docs/old_brand_inventory.py` rewrites `old-brand-inventory.md`
  (counts only, never quoted lines). `--stdout` prints it instead.
- **Growth check:** `--write-baseline FILE` saves today's totals by area and form; `--check FILE`
  exits 1 if any area and form total grew. The overseer runs this; CI does not.
- **Guard:** `tests/docs/test_old_brand.py` keeps the cleaned files at zero prose and domain
  matches. Add a file to its `CLEAN` list when it is cleaned.
- **Existing guard:** `tests/docs/test_brand_literals.py` already stops customer-visible brand
  literals in `app/`. It does not catch `askhava.com` on customer-visible lines (gap; T1011 closes it).

## What stays as written

- **History:** `docs/decisions.md`, `decisions-current.md`, `for-casey-review.md`, `handoff/`,
  `audit/`, `audits/`, `reviews/`, `archive/`, `PREBUILD.md`, `pilot/`, `rehearsal.md`. These
  record what was said at the time.
- **Sources:** `sources/` is read-only.
- **On purpose:** `app/core/data/brand.json`, `word_022_phrases.json`, `scripts/trace_spec.py`
  and the inventory, guard and these two review files.
- **Legal records:** re-issued under the new name, never edited (D-1933).

## Order of the switch

D-7316 records Casey's ask and Fable's ruling. The rename runs as build tasks in the quiet
window before the account checkpoint T127 completes, when no other build task can collide.

1. **Plan change 1 (D-7316).** The decision entry, `docs/account-checklist.md` switched to
   `LAFTLY_*` and `laftly_backup` so Casey enters each name once, and two tasks that T127
   waits on: T1008 writes `scripts/old_brand_rename.py`, a deterministic tool holding the
   name scheme, and T1009 lets one listed sweep task pass the task size and ownership limits.
   T127's deps order the graph only: the runner clears the waiting checkpoint on Casey's
   "accounts done" without checking deps, so Casey holds that answer until told the sweep
   merged.
2. **Plan change 2,** once T1008 and T1009 are done, every task that is not a T127
   descendant (today T299, T1005, T1006, T1000, T511) is done or blocked, and no lease is
   live: T1010 and T1011, with T1011 a dep of T127, and a harness task that keeps an owner
   answer from clearing a gate with unfinished deps. It also marks the D-1932 and D-3347 clauses superseded in
   `kit/superseded_decisions.json`, so prompts stop saying the old names stay only when they
   are gone.
3. **T1010, the sweep.** Runs the tool with `--apply` over code, tests, migrations, scripts,
   docs, kit, stand-ins, twin, runner, `.github/`, schemas, `Dockerfile`, `BUILD_BRIEF.md` and
   `CLAUDE.md` in one merge, then regenerates lock files and prompts, fixes the pinned tests
   and names every changed spec requirement ID in a decision. Migrations are edited in place:
   no database of record exists before T127, so a Railway test database made earlier is
   dropped and recreated. Every `askhava.com` reference becomes `laftly.com`, Laftly's only
   domain; Casey owns `askhava.com` for a different project, so nothing redirects from it.
4. **T1011, the guard.** Extends `test_old_brand.py` to the whole repo outside the kept areas
   and closes the `askhava.com` gap in `test_brand_literals.py`.
5. **External names,** Casey's steps after the build finishes and before Gate C:
   - Claude routine "Ask Hava build runner" and environment `ask-hava-build`
     (`BUILD_BRIEF.md:562-574`, `CC_START.md`, `PHONE_SETUP.md`). Rename in claude.ai first,
     then the docs.
   - The GitHub repo `casey451/askhava`, its URLs and the STATUS link. GitHub redirects old
     URLs, but the runner and routines name the repo.
   - Workflow and check names that branch rules pin (`.github/workflows/`, protected).
6. **Go-live line.** `old_brand_rename.py --check` passes (it skips the lines that record the rename, which `old_brand_inventory.py --zero` counts): only history, sources, the
   on-purpose files and the external names above remain, and then those external names too.

## Needs care

- **Shared with stand-ins:** the `X-Askhava-Message-Key` header is read by `stand_ins/`
  (protected). Rename both sides in one change.
- **Settings and cookies:** `askhava.*` Postgres settings (`askhava.csrf`,
  `askhava.vault_probe` and others) and the six `__Host-askhava-*` cookies (session, pre,
  signup, tier, device, probe). Renaming `__Host-askhava-session` signs everyone out once.
- **Generated and pinned files:** `.sqlx/`, `Cargo.lock`, `kit/allowed_crates.txt` and
  `tests/mutation/mutants.toml`. Regenerate, don't hand edit.
- **Schema ids:** `$id` in `app/server/rules_bridge.schema.json` is pinned by
  `tests/contract/test_rules_bridge.py` and `twin/rules_bridge.py`; `schemas/intake_*.json`
  too.
- **Checks that name the old word:** `test_brand_literals.py:71-78` (`INTERNAL = "askhava"`)
  and the exact allowance at `scripts/pii_scan.py:118`. T1010 updates both.
- **Queued work:** the doc trimming tasks (D-3856, D-6761: T512 to T514, T626, T141, T142,
  T171, T507, T509, T510, T625, T627, T629) and the app fix tasks T942 to T953, which also
  edit crate `CLAUDE.md` files, own those files. They are stage 6 and wait on T127, so they
  run after the sweep and see the new names.
