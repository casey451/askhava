# laftly-recovery: the nightly encrypted export and the backup checks

## Purpose
The layer-8 crate that keeps Laftly recoverable: the nightly `pg_dump -Fc` export, encrypted to an offline `age` recipient and stored under `exports/` (OPS-013, OPS-051, PRIV-018, PRIV-024, PRIV-029), each result recorded in `recovery.backup_check` and the `ops` audit log; with the monthly test restore into a throwaway database and the replay (`docs/architecture.md` sections 3 and 10).

## Never break
- With a configured line, replay checks the sent log even for an empty outbox and raises the job counter above visible job numbers. Redacted bodies cannot supply a number. See `replay_reserves_texted_numbers_even_with_an_empty_outbox`.
- No private key, identity or passphrase is ever a setting or sits on the host; the recipient is X25519 only and an export opens only with the test's own identity: `src/backup.rs::td_priv_09_the_recipient_is_x25519_only_and_no_private_key_is_a_setting`, `td_priv_14_an_export_is_unreadable_without_the_offline_key`, `bash tests/recovery/check_age_recovery.sh`.
- The export runs as `laftly_backup` (read-only, NOINHERIT, `pg_read_all_data` only, owns nothing, never granted to the app), its password only in `PGPASSWORD`, never on the command line or in a log: `td_ops_19_the_backup_role_dumps_what_the_app_role_cannot`.
- `pg_tool` takes only a PostgreSQL 16 binary found by name on `PATH`, never a newer major and never a fixed folder; its error names the tool and the `PATH` searched: `the_path_helper_takes_only_postgresql_16_and_names_what_it_searched`.
- `recovery.backup_check` is append-only for the app role; each row commits with its audit entry.
- The replay never resends a text Twilio's sent log already holds, never matches by a stored key, and moves no money: `src/tests/replay_ids.rs::td_ops_04_a_text_sent_before_the_restore_is_found_and_not_resent`, `td_ops_04_stripe_is_retried_and_unmatched_charges_are_flagged`.
- The test restore reads the app database only through a `pg_dump`, writes only to a database it creates on the throwaway service and always drops, runs the role bootstrap before `pg_restore --single-transaction`, and fails on a foreign owner or an app-role `UPDATE`/`DELETE` grant on an append-only table: `tests/recovery/tests/export_restores.rs::td_ops_26_a_restore_needs_the_roles_first_and_checks_owners_and_grants`.
- A failed test restore raises one High alert that never starts safe mode: `src/restore.rs::td_ops_22_a_failed_restore_raises_one_high_alert_and_no_safe_mode`.
- The restore drill never reads storage and never takes an `age` identity (the operator hands it a plain dump), and a vendor unreachable through every round fails the drill with no replay run written, never a guess (OPS-018): `src/tests/service.rs::td_ops_04_stripe_down_every_round_fails_the_drill_and_guesses_nothing`.
- Keep the patched backup dependencies and leave `ssh` off: `tests/test_age_lock_guard.py`.

## Detail
`app/recovery/NOTES.md`: one entry per line, `- [REQUIREMENT-IDS] (section) text`; grep it by ID, file or word (`grep -n 'OPS-013' app/recovery/NOTES.md`), never read it whole; append yours, one line each (`docs/code-docs.md` section 2).
