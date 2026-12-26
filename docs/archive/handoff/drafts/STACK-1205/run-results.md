# Stage-5 drafts refreshed on main (overseer, December 5, 2026, about 07:10Z; D-6639)

After T718's final merge, `IMPL-AL/T719`, `IMPL-AN/T736` and `IMPL-AN/T760` no longer applied on main. These patches are the same drafts re-applied by hand, each on the one before, starting from main 4968567 plus `IMPL-AK/T860-on-main.patch.txt`:

- `T719.patch.txt`: `app/server/src/lib.rs` registration rewritten onto main's (`register_request_wait`, then `register_card_timers` with main's `run_card_timer_next_at`).
- `T736.patch.txt`: the `use askhava_jobs::api` import gains `current`; `regular_place` takes the draft's loop over every unsent live job; the draft's `linked_live_trade` hunk is dropped (main already reads the job through `jobs::current` with no raw SQL).
- `T760.patch.txt`: applies as is on the two above.

`IMPL-AS/T823`, `IMPL-AO/T892`, `IMPL-AM/T876` and `IMPL-AR/T878` then apply unchanged, in that order. rustfmt applied. PostgreSQL 16, every migration, live SQLx, `--test-threads=2`, `--no-fail-fast`, sources touched before the build: 41 of 44 suites in `web_*`, `intake_*`, `cards_out*`, `request_no_reply`, `update_email*`, `consent_*` green, and `name_address_answer` 5/5. The three reds are the known ones from `IMPL-AN`/`IMPL-AR`/`IMPL-AS`:

- `intake_second_miss` 13/14 (T823's setup precondition, line 755);
- `request_no_reply` 52/53 (T719's D-6458 test correction);
- `web_update_choice` 1/27 (T878's setup needs T801's no-text web code check).

Each task applies its own patch on main once its predecessors have merged; the worker resolves any later drift.
