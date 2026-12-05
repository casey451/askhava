# T860 draft refreshed on main (overseer, December 5, 2026, about 04:20Z; D-6637)

`T860-on-main.patch.txt` is `T860.patch.txt` (IMPL-AK, with IMPL-AM part A and IMPL-AO part A) applied on main 4968567 (after T718 and T538), with three hand changes:

1. `app/intake/src/web_dispatch.rs`: the `use` block re-merged (main's `photo_job_of` import kept beside the draft's new imports).
2. `app/server/src/lib.rs`: the page card timer registration placed after main's `run_card_timer_next_at` registration.
3. `app/messaging/src/update_emails.rs`: `cards_out_web` and `cards_out_web_page_email` added to `TEXT_ONLY_UPDATES` (now 24), the PLAN GAP T860 attempt 2 reported (`update_email_sends` `td_txt_39_the_update_lists_split_update_texts`).

rustfmt (edition 2024) applied. PostgreSQL 16, every migration including 0221, live SQLx, `--test-threads=2`:

- `web_card_on_page` 18/18; `update_email_sends` 9/9.
- `askhava-intake` lib 907, `askhava-messaging` lib 66, `askhava-quotes` lib 70: all pass.
- Integration, all green: `cards_out`, every `intake_order*` suite (12), every `web_*` suite (9).

Left for the worker: `.sqlx` (`cargo sqlx prepare`), the docs, the review findings attempt 1 fixed (lost with it: attempt 1's head was never pushed), and the two tests attempt 1 added (22/22 then).
- clippy `-p askhava-intake -p askhava-messaging -p askhava-quotes -p askhava-server --all-targets -D warnings`: clean.
