# ChatGPT job IMPL-BD: refresh the T823 and T906 drafts onto the new base

**This job needs code back: two patch files and a notes file (see Return).**

## Background

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16; a Cargo workspace) connects homeowners with local businesses. Two intake tasks run next, in this order: **T823** ("How soon?", the emergency choice and the name-and-address question) and then **T906** (the age stop's job cancel retries after a lost race). Each already has a draft that ChatGPT wrote and Claude ran green: `old-drafts/T823.patch.txt` (IMPL-AS) and `old-drafts/T906.patch.txt` (IMPL-AV). The run results are next to them.

Since then the code moved. The new base (`base/`) is current `main` plus T901's finished work: the web-chat age bar (`base/kit/prompts/T901.md`; its change to `replies.rs` alone is `T901-replies-change.diff`, 22 lines). Both old drafts now fail to apply **only in `app/intake/src/replies.rs`**. Every other file applies cleanly.

## What to do

1. **T823:** rebase `old-drafts/T823.patch.txt` onto `base/`. Keep every change it makes; in `replies.rs`, merge its hunks with T901's change so both behaviours survive. Don't drop or rewrite T901's lines.
2. **T906:** rebase `old-drafts/T906.patch.txt` onto `base/` **with your new T823 patch already applied** (T906 runs after T823). Same rule for `replies.rs`.
3. Keep each draft's own fixes noted in its run results: for T823, the `td_int_20_first_sms_into_web_request_stops_child` setup fix described in `old-drafts/IMPL-AS-run-results.md`. Change nothing else.
4. The prompts `base/kit/prompts/T823.md` and `T906.md` are the authority if anything conflicts. Their owned files are the only files a patch may touch, plus the shared `app/intake/src/api.rs` re-exports.
5. Skip `docs/decisions.md`, `docs/architecture.md` and any `NOTES.md`; Claude will rebuild those append-only lines.

## Rules

- Never weaken a test. No raw `sqlx::query*` and no cross-schema queries in `app/` files (TD-SEC-10). Functions under 50 lines, no `unsafe`, no `#[allow]` without a reason. rustfmt style (edition 2024). Fake data only.
- Check that every name used still exists in `base/` (T901 may have renamed or moved something in `replies.rs` or `web_chat.rs`).
- Say "can't tell" in NOTES instead of guessing.

## Return (all three required)

1. `T823.patch.txt`: a unified diff (`diff --git a/... b/...`) against `base/`.
2. `T906.patch.txt`: a unified diff against `base/` plus your T823 patch.
3. `NOTES.md.txt`: for each patch, how you merged the `replies.rs` hunks with T901's change, anything else that moved, and what you couldn't check.
