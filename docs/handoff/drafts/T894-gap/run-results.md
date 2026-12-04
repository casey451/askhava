# T894 PLAN GAP: fixture failures (overseer, December 4, 2026, 13:00Z to 13:40Z)

Branch `claude/wip/T894-a1` (9986c10) on PostgreSQL 16, `SQLX_OFFLINE=true`. All of these pass on `main` (CI green; `release_recovery` and `clock_composition` re-run locally on main 91f3109: green).

| File | Failed on T894's branch |
|---|---|
| tests/integration/tests/accepted_quote_email.rs | 1 of 4 |
| tests/integration/tests/connect_moves.rs | 6 of 62 |
| tests/integration/tests/vault_phone_grant_review.rs | 1 of 52 |
| tests/integration/tests/vault_release_races.rs | 10 of 57 |
| app/server/tests/clock_composition.rs | 1 of 7 |
| app/server/tests/safe_mode_release.rs | 2 of 4 |
| app/server/tests/safe_mode_release_once.rs | 3 of 4 |
| app/server/tests/address_rerelease.rs | 2 of 4 |
| app/server/tests/confirm_route.rs | 1 of 9 |
| app/server/tests/name_address_answer.rs | 1 of 5 |
| app/server/tests/release_contact_choice.rs | 2 of 2 |
| app/server/tests/release_recovery.rs | 6 of 6 |
| app/server/tests/safe_mode_address_in.rs | 3 of 3 |

Passed unchanged on the branch: saved_card, clock_composition_portal, intake_order_two_jobs, intake_order_two_jobs_rules, help_requests, job_text_store, card_fingerprint_free_win, confirm_press_code (integration); business_portal_route, confirm_press_ended, confirm_press_moves, data_download_contents, photo_answer_binding, photo_upload_route, quote_withdraw_route, released_job_page, business_account_route, confirm_code_pick_binding, door_matrix, job_answers_shown, job_page_route (server).

Cause: each failing fixture links a pre-made job to its request only through `api::record_answer` on a `job.<trade>.p0` question and never writes `intake.request_job`; T894 (D-6038) resolves only through `request_of_subject`.

## Fable's ruling (verbatim summary)

New harness task before T894 corrects the 13 fixtures on `main`; T894 keeps its code and files. Integration fixtures add the `intake.request_job` insert mirroring `set_first_job` (as `guarded_enqueue.rs` does). Server fixtures open the job through `askhava_intake::api::begin_job` (precedent: `text_pick_route.rs`, `opted_out_pick_route.rs`, `job_answers_shown.rs`, `web_chat_after_code.rs`) and build on the returned ID; a second job on one request uses a second trade (else `Opened::Existing`); no raw SQL in `app/` (TD-SEC-10). Rejected: a test-only public intake API; moving the server tests (about 5,900 lines). Risks: `begin_job` creates as `Actor::Homeowner` and queues no-reply tasks (counts may shift, likely `clock_composition`).
