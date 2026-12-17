# Core guide line 28 as it stood on December 16, 2026

Moved verbatim from `app/core/CLAUDE.md` line 28, which a split cut off mid-backtick; the whole bullet is now the guide's schema-grants line and core NOTES' `(never 21)` line (doc trim PR 9, Fable's PR 6).

- A new table in any schema gets SELECT, INSERT only for the app role; a table that needs UPDATE or DELETE gets an explicit `GRANT ... Guarded by `tests/integration/tests/schema_grants.rs`. More: `(never 21)` in NOTES.md.
