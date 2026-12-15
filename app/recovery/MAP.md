# `askhava-recovery` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/api.rs`: The public face of `askhava-recovery`: everything other crates may call.
- `src/backup.rs`: The nightly encrypted export and the PostgreSQL tool path helper.
- `src/lib.rs`: Recovery (`askhava-recovery`, layer 8): the nightly encrypted export and the backup checks.
- `src/models.rs`: The nightly export's settings and `recovery`'s error.
- `src/replay.rs`: The replay after a restore.
- `src/restore.rs`: The monthly test restore into a throwaway database.
- `src/service.rs`: The restore drill: an operator-supplied plain dump restored into a fresh database, then the replay, recorded in `recovery.restore_drill`.
- `src/tests/`: in-crate tests (4 files).
