# IMPL-AU3 run results (overseer, December 5, 2026, about 14:20Z; D-6651)

`T801.patch.txt` is the cumulative T801 draft (ChatGPT's IMPL-AU2 then IMPL-AU3, rustfmt'd), as a diff against this stack: main acf8a97 (after T860 and T719) plus `STACK-1205/T736`, `STACK-1205/T760`, `IMPL-AO/T892`, `IMPL-AM/T876`, `IMPL-AW/T866`, `IMPL-AR/T878`. On main after those tasks merge (T866 merged with review fixes beyond IMPL-AW), expect a few hunks to need re-placing. Size: 966 added, 371 deleted (1,337 raw changed lines, tests included).

PostgreSQL 16, every migration, live SQLx, `--no-fail-fast`, sources touched before the build:

- Green: `home_request_box` 7/7 (T866's `t866_verified_stop_remains_reachable`), `web_chat_route` 4/4, `web_chat_stops` 7/7, `web_chat_photos` 68/68 (unchanged file; the 409 same-contact refusal holds), every `web_*` and `consent_*` integration suite, `askhava-site`, `askhava-security`.
- `web_chat_after_code` 1/5: `t801_spanish_off_notice_on_code_post_once` passes. Red: the three TD-INT-43 tests fail in the `ask` setup (line 237: the name-and-address question never opens; the fixture loads the catalog but sets up no eligible business, so ZIP 86403 is re-asked: use a served or API-level business set-up as `web_dispatch_zip.rs` does, kept free of raw SQL in `app/`); `td_ai_30_a_stated_name_is_removed_from_a_later_turn` (line 408).
- `web_update_choice` 26/27: `opted_out_number_stays_opted_out` (line 547, `opt out: Database`); not yet shown to be T801's (it was red with IMPL-AU too; check it on the T878 base first).
- clippy: `receive_chat_reply` and `Entry::Chat` in `app/intake/src/replies.rs` are dead once the chat runs on web dispatch; delete them (D-6651).
- The production upload mount is dropped (T539 mounts it).
