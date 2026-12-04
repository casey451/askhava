# IMPL-AQ and IMPL-AR run results (overseer, December 4, 2026, about 22:40Z)

Same stack as `docs/handoff/drafts/IMPL-AN/run-results.md` (T718's work branch with main; then T860, T719, T736), now with:

5. T760: `IMPL-AN/T760.patch.txt`, replaced by ChatGPT's IMPL-AQ (no coverage pass while a job-unsure, ALSO or SPLIT clarification was just sent);
6. T892: `IMPL-AO/T892.patch.txt` (unchanged, re-cut on the new T760);
7. T876: `IMPL-AM/T876.patch.txt`, now with its test calling T892's real `store_web_update_address` (the draft called `store_web_update`, a name that does not exist);
8. T878: `IMPL-AR/T878.patch.txt` (ChatGPT IMPL-AR, first implementation; notes `NOTES.md.txt`).

PostgreSQL 16, every migration, live SQLx, `--test-threads=2`, rustfmt'd:

- `intake_order_job_unsure` 18/18 (the T760 regression is fixed), `intake_also_coverage` 3/3, `intake_follow_up_joins` 7/7.
- `cards_out_email` 11/11 (T876's test now runs, against T878's and T892's API).
- `web_update_store` 13/13, `web_card_on_page` 18/18, and 22 more intake and web suites green (28 green in all).
- `web_update_choice` (T878's test) 1/27: every failing case stops in the shared setup at line 205, `assert!(queued.is_empty())` after `check_code_replay`, which queues a `consent` text. T878's acceptance already says that setup needs the no-text web code check T801 adds; re-run it on T878's claim base.
- Expected, as before: `request_no_reply` 52/53 (T719's D-6458 correction) and `architecture_migrations` `td_sec_10` on `photos.rs` (T718, D-6616).
- `cargo clippy -D warnings`: clean except `request_no_reply.rs:539` (T719's test).
