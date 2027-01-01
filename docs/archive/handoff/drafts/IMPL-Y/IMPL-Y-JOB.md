# ChatGPT job IMPL-Y (T723: a still-unsure job type gets INT-040's path)

Repo: casey451/askhava. Fake data only. Rust 2024, functions under 50 lines, clippy -D warnings clean, rustfmt. Never weaken a test.

**Task:** `T723-prompt.md` (goal, acceptance, rulings). It is the spec; `T723-draft.md` is an older unrun draft (the prompt wins).

**Base** (apply in order on T874's branch head 38811356, now on main as #1767): `docs/handoff/drafts/IMPL-V/T874-web_last_question.rs.txt` at `tests/integration/tests/web_last_question.rs`; `docs/handoff/drafts/IMPL-W/T858.patch.txt`; `docs/handoff/drafts/IMPL-W3c/T859.patch.txt`; `docs/handoff/drafts/IMPL-X/T875-rebased.patch.txt`. `files/` holds that stack's result for the files you change or read most (`order_dispatch.rs`, `update_texts.rs`, `matching.rs`, `routing.rs`, `card_pool.rs`, `categories.yaml`, `web_dispatch.rs`).

**Test:** `files/intake_order_job_unsure.rs.txt` (ChatGPT's TESTS-8; failed on main only because it imports `web_dispatch`, which the base now has) goes to `tests/integration/tests/intake_order_job_unsure.rs`. Extend it as the prompt's D-6325 L01 and D-6434 rulings say (pool case through card release, exact recipient IDs, two-job precedence, picture-no-advance). Correct an assertion only toward the spec.

**Owned files only:** `app/intake/src/order_dispatch.rs`, `app/quotes/src/update_texts.rs`, the test; plus shared `api.rs`, `app/messaging/templates/en.json`/`es.json` (`job_unsure` in both), crate `CLAUDE.md`/`NOTES.md`, `docs/architecture.md`. `routing.rs`, `conversation.rs`, `service.rs` unchanged. A needed change elsewhere is a `PLAN GAP:` with file:line.

**Return:** one full patch `T723.patch.txt` against the base (not incremental) and `NOTES.md.txt` (what you did, any PLAN GAP, anything you could not check).
