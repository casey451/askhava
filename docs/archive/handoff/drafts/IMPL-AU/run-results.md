# IMPL-AU run results (overseer, December 5, 2026, about 02:00Z)

ChatGPT's T801 first implementation (`T801.patch.txt`, rustfmt'd; notes `NOTES.md.txt`), on the stack described in `docs/handoff/2026-12-05-0045.md` (addendum 01:25Z), with `#![recursion_limit = "256"]` added to `app/site/src/lib.rs` as T718 did on main. PostgreSQL 16, every migration, live SQLx, `--test-threads=2`. Not yet wired by a plan change.

- **T878's `web_update_choice` 26/27** (it was 1/27): the no-text web code check clears its shared setup.
- All other `tests/integration/tests/web_*` and `consent_*` suites green (15 files).
- `askhava-site` lib and `askhava-security` green (no route problem).
- `askhava-server --test web_chat_after_code` 0/5 (T801's own file; failures at lines 221, 373 and 427: an outbox count of 2 where 1 is expected, a stated name kept in a later turn's answers, and a missing Spanish off-notice).
- `askhava-server --test home_request_box` 6/7: `t866_verified_stop_remains_reachable` (T866's draft test, line 671: the page lacks "unsubscribed" and "Stop texts" after the switch).
- Not done by the draft: mounting T996's upload handler (T996 is on main, not on this stack base); the count is about 706 lines against T801's 700.

Next: either a ChatGPT follow-up (IMPL-AU2, with these failures and T996's real handler from main) or wire it as a partial pointer and let T801's worker finish.
