# IMPL-BH run results (overseer, December 7, 2026, about 02:25Z)

Base: `origin/main` 4267231. `T631.patch.txt` applies as is. `T579.patch.txt` applies with `--exclude=docs/decisions.md`, because its decisions hunk assumed D-6806, which is now taken; the worker writes its own entry.

Run with PostgreSQL 16 (`pgsetup.sh`) and `DATABASE_URL` set:

| Check | Result |
|---|---|
| `cargo test -p askhava-integration --test pick_notice_texts` | 4 passed |
| `cargo test -p askhava-integration --test auto_confirm` | 14 passed (T631's fixture: Active account and a `CR-37` ROC check) |
| `cargo test -p askhava-integration --test confirm_window --test business_notices --test pressed_notice` | 61, 7 and 3 passed, unchanged |
| `cargo fmt --all --check` | clean |
| `cargo clippy -p askhava-picks -p askhava-integration --tests -- -D warnings` | clean |

- T579's `handlers.rs` change adds no SQL (no `.sqlx` step).
- Not run: the full workspace suite, prehandin, Ally.
