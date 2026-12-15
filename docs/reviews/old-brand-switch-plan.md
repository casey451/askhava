# Switching the old name "Ask Hava" out before go-live

The product is Laftly. The old name survives as prose ("Ask Hava") in docs and as the internal
name `askhava` in code, settings, accounts and tooling. Casey asked on December 15, 2026 that it
be taken out of everything before go-live. This plan says what changes, in which order, and what
stays. Counts by file are in `old-brand-inventory.md`, written by
`python3 tests/docs/old_brand_inventory.py`.

## Tools

- **Inventory:** `python3 tests/docs/old_brand_inventory.py` rewrites `old-brand-inventory.md`
  (counts only, never quoted lines). `--stdout` prints it instead.
- **Growth check:** `--write-baseline FILE` saves today's totals by area and form; `--check FILE`
  exits 1 if any area and form total grew. The overseer runs this; CI does not.
- **Guard:** `tests/docs/test_old_brand.py` keeps the cleaned files at zero prose and domain
  matches. Add a file to its `CLEAN` list when it is cleaned.
- **Existing guard:** `tests/docs/test_brand_literals.py` already stops customer-visible brand
  literals in `app/`. It does not catch `askhava.com` on customer-visible lines (gap, step 7).

## What stays as written

- **History:** `docs/decisions.md`, `decisions-current.md`, `for-casey-review.md`, `handoff/`,
  `audit/`, `audits/`, `reviews/`, `archive/`, `PREBUILD.md`, `pilot/`, `rehearsal.md`. These
  record what was said at the time.
- **Sources:** `sources/` is read-only.
- **Applied migrations:** edited migrations break the checksum; new ones rename instead.
- **On purpose:** `app/core/data/brand.json`, `word_022_phrases.json`, `scripts/trace_spec.py`
  and the inventory, guard and these two review files.
- **Legal records:** re-issued under the new name, never edited (D-1933).

## Order of the switch

1. **Record the decision.** A new decision entry quotes Casey's December 15 words and
   supersedes the "`askhava_*` identifiers stay" clause of D-1932 and D-1933 and the "internal
   `askhava` names stay" clause of D-3347. Add it to `kit/superseded_decisions.json` and fix
   `docs/decisions-current.md:65` and `:72`. This goes through the plan-change route.
2. **Locked docs.** In the same plan change, first commit: same-line swaps only ("Ask Hava" to
   "Laftly") in locked files (`BUILD_BRIEF.md`, `CLAUDE.md`, `docs/spec/`, architecture,
   catalog). No lines added or removed, so `trace_spec` citations hold.
3. **Identifiers, env vars, roles.** Rename `askhava_*`, `ASKHAVA_*`, `askhava-<crate>`,
   `askhava.<setting>` and the Postgres roles `askhava_app`, `askhava_migrator`,
   `askhava_backup`. Do this before T127 (Casey sets up the test accounts) is done: before then
   it is code only; after, every rename is a migration plus a secret rotation on Railway, Stripe,
   Resend, Sentry and the AI provider (`docs/account-checklist.md:18-24,62-75`), and again for
   the live accounts at Gate C.
   Replace every `askhava.com` address, link and mail address with its `laftly.com` form.
   `laftly.com` is Laftly's only domain. Casey owns `askhava.com` for a different project
   (December 15, 2026), so nothing redirects from it and Laftly must not use it.
4. **External names.** Each needs Casey or a careful hand:
   - Claude routine "Ask Hava build runner" and environment `ask-hava-build`
     (`BUILD_BRIEF.md:562-574`, `CC_START.md`, `PHONE_SETUP.md`). Rename in claude.ai first,
     then the docs.
   - The GitHub repo `casey451/askhava`, its URLs and the STATUS link. GitHub redirects old
     URLs, but the runner and routines name the repo.
   - Workflow and check names in `.github/workflows/` (protected; branch rules name checks).
   - `/srv/askhava`, the `askhava-server` binary and the `askhava` unix user in `Dockerfile`.
5. **Comments in `app/`.** After step 3, so each file is touched once.
6. **Brains.** `docs/brains/` lines are pasted into prompts, so regenerate with
   `python3 scripts/gen_prompts.py` and update `tests/test_gen_prompts.py` in the same change.
7. **Turn the guard into a ratchet.** Extend `test_old_brand.py` from the cleaned list to the
   whole repo with history excluded, and close the `askhava.com` gap in
   `test_brand_literals.py`.
8. **Go-live line.** The inventory shows 0 in every rename category; only history, sources,
   applied migrations and the on-purpose files remain.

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
  and the exact allowance at `scripts/pii_scan.py:118`. Update with step 3.
- **Queued work:** the doc trimming tasks (D-3856, D-6761: T512 to T514, T626, T141, T142,
  T171, T507, T509, T510, T625, T627, T629) and the app fix tasks T942 to T953, which also
  edit crate `CLAUDE.md` files, own those files. Do the switch after them or fold it into them, not alongside.
