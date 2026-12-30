# `laftly-recovery` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/api.rs`: The public face of `laftly-recovery`: everything other crates may call.
- `src/backup.rs`: Makes the nightly encrypted backup of the database.
- `src/backup/tests.rs`: Tests the backup module.
- `src/lib.rs`: Backups, and getting back from one (`laftly-recovery`, layer 8).
- `src/models.rs`: The backup's settings and this crate's errors.
- `src/replay.rs`: Rebuilds what a restored backup missed, from Twilio's and Stripe's own records.
- `src/restore.rs`: Restores a fresh dump into a throwaway database once a month, to prove that it works.
- `src/service.rs`: The restore drill: restores an operator's decrypted backup, then replays what it missed.
- `src/tests/`: unit tests (3 files).
