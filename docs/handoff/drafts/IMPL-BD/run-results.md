# IMPL-BD run results (overseer, December 6, 2026, about 17:55Z; D-6744)

ChatGPT's refresh of IMPL-AS (T823) and IMPL-AV (T906) onto main 739961b merged with T901's WIP (`claude/wip/T901-a1`, bdce4715a6; local merge 9f76fea). The old drafts failed only in `app/intake/src/replies.rs` after T901. `T823.patch.txt` is against that merge; `T906.patch.txt` is against it plus `T823.patch.txt`. Both rustfmt'd (edition 2024) after the runs (formatting only). PostgreSQL 16, every migration, live SQLx, `--test-threads=2`:

T823:
- `intake_second_miss` 14/14 (IMPL-AS was 13/14; the first-SMS test's consent counts are now channel-aware, see NOTES: one web_chat and one new sms consent, total two; confirm in review).
- `name_address_answer` 5/5; `askhava-intake` lib 907/907; `askhava-quotes` lib 70/70.
- clippy `-D warnings` on intake, quotes, integration and server, all targets: clean.

T906 (on top of T823):
- `age_stop_races` 19/20. Red: `td_int_65_first_carrier_text_waiting_on_stop_keeps_web_only_consent` (`age_stop_races.rs:236` in `settled`): `under_18` outbox rows 0, expected 1, for a web-only request whose first carrier text races the stop. It passed in IMPL-AV before T535 and T901 changed web-only consent and the web age bar; the worker decides from INT-038/T901's rules whether the reply now belongs on the page (fix the test toward the spec) or the code must still queue it.
- `intake_second_miss` 14/14; `askhava-intake` lib 907/907.
- clippy `-D warnings` on intake, ops and integration, all targets: clean.

Not run: the full workspace, e2e, Ally. Docs (`docs/decisions.md`, `docs/architecture.md`, NOTES) are left to the workers. NOTES.md.txt lists ChatGPT's merge choices; the TD-INT-65 chat control was rewritten for T901's lock order (`verified_turn` takes the homeowner lock first) — check it against the spec in review.
