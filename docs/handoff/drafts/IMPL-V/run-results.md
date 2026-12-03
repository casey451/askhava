# IMPL-V run results (day overseer, Dec 3, 2026, local PostgreSQL 16)

## V1: td_priv_21 download test made exact (not wired; needs a home task)
- Base main 4ceee7fa. File `td_priv_21-homeowner_portal_route.rs.txt` = ChatGPT's file plus rustfmt (edition 2024; one array reflowed).
- `homeowner_portal_route` 13/13; `td_priv_21_download_my_data_holds_only_her_own_items` 5 more runs, 5/5; fmt clean; clippy `-D warnings` clean.
- Every old assertion kept; the whole-file `0199` check becomes: five phone forms forbidden in the whole file, `example.test` forbidden in the whole file, every string outside a key `at` free of `0199`/`example.test`/`https://`, each `at` a canonical RFC 3339 timestamp, and the raw `0199` count equal to the count inside validated `at` values (text must equal the canonical JSON).

## V2: T874 coverage tests (D-6519)
- Base T874 head 38811356. File `T874-web_last_question.rs.txt` = ChatGPT's file (original 545 lines unchanged, 11 tests appended) plus rustfmt.
- Pass: `askhava-intake` 899/899; `web_last_question` 19/19; `guarded_enqueue` 10/10; `under_13_purge` 6/6.
- Branch coverage (cargo-llvm-cov 0.9.1 `--branch`, nightly-2026-10-15, those four test sets only, test files excluded): `conversation.rs` 53 of 80 branches covered; **every branch on a line T874 adds or changes is covered**; the 27 uncovered branches are all on main's unchanged lines (94-106, 168-173, 630-632, 681, 686, 719, 725, 735), which the full-workspace run covers on main (84.72). A subset lower bound, not CI's number.

## V3: T906 reply-path recheck (untested)
- Not run. PLAN GAP: the recheck lands in `app/intake/src/replies.rs`, outside T906's `owns` (cap 3 -> 4). It moves the carrier reply dispatcher to homeowner-then-conversation locks and states open risks (safety-only text racing a close; own-age text racing a close; web chat's reverse lock order D-6062(H)). Needs a Fable ruling and an Opus privacy review before wiring.
