# IMPL-W2b run results (overseer, December 3, 2026, local PostgreSQL 16, cargo -j 2, --test-threads=2)

Base: main 75634e4, then `T899.patch.txt`, then `T906.patch.txt` (full replacements of IMPL-V3's T899 and IMPL-W2's T906; apply in that order on a tree without the older drafts). Nothing changed by the overseer.

- `age_stop_races`: 20 passed, 0 failed
- `under_13_purge_sender`: 23 passed, 0 failed
- `under_13_purge`: 6 passed; `under_13_purge_complete`: 1 passed; `under_13_purge_job_data`: 3 passed
- `askhava-intake` (lib tests): 899 passed, 0 failed
- clippy `--keep-going -p askhava-intake -p askhava-ops -p askhava-integration --all-targets -D warnings`: clean
- rustfmt (edition 2024) `--check`: not clean (12 diffs); run `cargo fmt`
- Not run: smoke, E2e, Ally, coverage, the other integration binaries.

Earlier run (`docs/handoff/drafts/IMPL-W/W2-run-results.md`): `age_stop_races` 3/20 and `under_13_purge_sender` 12/23 on IMPL-V3's T899 plus IMPL-W2's T906.
