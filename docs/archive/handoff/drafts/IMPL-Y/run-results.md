# IMPL-Y (ChatGPT's partial T723 draft) run results (overseer, December 4, 2026, 00:55Z, local PostgreSQL 16)

Base: the IMPL-X stack above plus `IMPL-X/T875.patch.txt`, then ChatGPT's IMPL-Y `T723.patch.txt` (its `app/intake/CLAUDE.md` hunk did not apply and was dropped). Overseer fixes, both in `T723-y1-as-run.patch.txt`: `order_dispatch.rs` `.fetch_all(tx)` moved `tx` (now `&mut *tx`); test `text_in` overflowed on a stored contact UUID (now wrapping arithmetic). One new `sqlx::query!` lacks an offline cache entry (run without `SQLX_OFFLINE`).

- `intake_order_job_unsure`: 8/9. `pool_catalog` fails in `release_pool_card`: after SEND and `run_cards_approved`, `quotes.job_card` holds no business (expected the R-6 and B-6 businesses).
- ChatGPT's own NOTES list four more open items (per-job set scoping, two-job precedence, picture-no-advance, singleton probes). Partial; not an acceptance pointer. Fix round IMPL-Y2 sent December 4, 00:50Z.
