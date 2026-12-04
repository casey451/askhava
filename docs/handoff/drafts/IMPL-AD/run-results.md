# IMPL-AD run results (overseer, December 4, 2026, about 15:00Z)

PostgreSQL 16, `SQLX_OFFLINE=true`, after `rustfmt --edition 2024` (the `.patch.txt` files here are the formatted diffs).

- On T894's work branch `claude/wip/T894-a1` (9986c10) plus both patches: integration `accepted_quote_email` 4/4, `connect_moves` 62/62, `vault_phone_grant_review` 52/52, `vault_release_races` 57/57, `architecture_migrations` 7/7; server `address_rerelease` 4/4, `clock_composition` 7/7, `confirm_route` 9/9, `name_address_answer` 5/5, `release_contact_choice` 2/2, `release_recovery` 6/6, `safe_mode_address_in` 3/3, `safe_mode_release` 4/4, `safe_mode_release_once` 4/4 (39 previously failing tests now pass).
- On main 130bb3d plus `T999.patch.txt` only: the nine server files 44/44.
- `cargo clippy -p askhava-integration -p askhava-server --tests -- -D warnings`: clean.
- Three test functions over 50 lines (`address_rerelease` td_int_39, `confirm_route` td_sec_37, `accepted_quote_email` td_pick_42) have the same length on main; the patch does not lengthen them.
