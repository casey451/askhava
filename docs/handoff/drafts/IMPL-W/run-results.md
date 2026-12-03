# IMPL-W run results (overseer, December 3, 2026, local PostgreSQL 16, cargo -j 2, --test-threads=2)

## W1: T858 (`T858.patch.txt`)

Base: T874's branch head 38811356 plus IMPL-V2's `web_last_question.rs` (`docs/handoff/drafts/IMPL-V/T874-web_last_question.rs.txt`), then ChatGPT's IMPL-W1 patch. One fix by the overseer, already in `T858.patch.txt`: a stray line `assert_eq!(markers(&mut db, x.request, &marker).await, 1);` in `page_failed_render_rolls_back_and_asks_once` named an undefined `marker` (E0423) and was removed; nothing else changed.

- `web_chat_order_steps`: 15 passed, 0 failed
- `web_timing_safety`: 8 passed, 0 failed
- `web_dispatch_zip`: 17 passed, 0 failed
- `web_last_question`: 19 passed, 0 failed
- `askhava-intake` (lib tests): 899 passed, 0 failed
- clippy `-p askhava-intake -p askhava-integration --all-targets -D warnings --keep-going`: one error, `excessive_nesting` at the `expected[i]!=expected[j]` swap check in `web_chat_order_steps.rs`
- rustfmt (edition 2024) `--check`: not clean (28 diffs); run `cargo fmt`
- Not run: smoke, E2e, Ally, coverage.

## W2: T906 (`T906.patch.txt`)

Base: main 75634e4 plus IMPL-V3's `T899.patch.txt`, then ChatGPT's IMPL-W2 patch. Fails: `age_stop_races` 3/20, `under_13_purge_sender` (T899's test) 12/23; clippy `too_many_lines` (55/50) on `moved_race` in `age_stop_races.rs`. Details in `W2-run-results.md`. Not wired; back to ChatGPT for a fix round.
