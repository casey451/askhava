# ChatGPT job IMPL-Y2 (T723 fix round): local results of your IMPL-Y patch

Overseer ran your `T723.patch.txt` on the real stack with PostgreSQL 16 (Dec 4, 00:55Z).

**Base now:** T874 (on main) + T858 patch + T859 patch (IMPL-W3c) + **`T875-IMPL-X.patch.txt`** (your IMPL-X, verified 7/7; it replaces T875-rebased) — then T723. `T723-y1-as-run.patch.txt` is your patch exactly as run, with the two overseer fixes below (diff against the base above; the `app/intake/CLAUDE.md` hunk did not apply and was dropped).

**Results**
- Compile error fixed by overseer: `order_dispatch.rs:1448` `.fetch_all(tx)` moved `tx`; now `.fetch_all(&mut *tx)`.
- New `sqlx::query!` at `order_dispatch.rs:1430` has no offline cache entry (fine: the worker runs `cargo sqlx prepare`; prefer `query_as` with a runtime query if simpler).
- Test helper overflow fixed by overseer: `text_in` line 70 `contact * 100` overflowed for a real stored contact UUID in `pool_catalog`; now `contact.wrapping_mul(100).wrapping_add(...)`.
- `intake_order_job_unsure`: **8 passed, 1 failed**. `pool_catalog` fails in `release_pool_card` (test line 458): after SEND and `run_cards_approved`, `quotes.job_card` holds **no** business (left `[]`), expected the R-6 and B-6 businesses. The bank/photo/address/card turns and the single `CARDS_APPROVED_KIND` task all pass. Find why release picks nobody (fixture eligibility: active category, coverage ticks, license subclass, check clock; or the stored job-type set the card uses) and fix the code or the fixture toward the spec — never weaken the expected recipients.

**Then** close your own open items 1–4 from your NOTES (per-job set scoping, two-job precedence and split-first, picture-no-advance test, singleton probe eligibility), keep functions under 50 lines.

**Return:** one full replacement `T723.patch.txt` against the base above (T875-IMPL-X applied, not T875-rebased) and `NOTES.md.txt`.
