# IMPL-AN and IMPL-AO run results: the stage-5 intake stack (overseer, December 4, 2026, about 22:00Z)

One linear stack, each patch against the one before. Base: T718's work branch `claude/wip/T718-a1` merged with main e58b35b. PostgreSQL 16, every migration, live SQLx, `--test-threads=2`. Patches were rustfmt'd.

| Order | Task | Patch | From |
|---|---|---|---|
| 1 | T860 | `IMPL-AK/T860.patch.txt` | IMPL-AK, IMPL-AM part A (function split), IMPL-AO part A (template fix; the overseer renamed its email key `cards_out_web_page_email`, since T876's test fixes `cards_out_web_email` as the cards-out email's own key) |
| 2 | T719 | `IMPL-AL/T719.patch.txt` | IMPL-AL plus the `register_card_timers` helper |
| 3 | T736 | `IMPL-AN/T736.patch.txt` | IMPL-AN |
| 4 | T760 | `IMPL-AN/T760.patch.txt` | IMPL-AN |
| 5 | T892 | `IMPL-AO/T892.patch.txt` | IMPL-AO part B |
| 6 | T876 | `IMPL-AM/T876.patch.txt` | IMPL-AM part B, re-applied after the rename |

With all six applied:

- New suites: `web_card_on_page` 18/18, `web_update_store` 13/13 (T892), `intake_follow_up_joins` 7/7 (T736), `intake_also_coverage` 3/3 (T760).
- `askhava-messaging` 66/66 (the `template_registry` every-kind render now passes), `askhava-quotes` 70/70 (TD-TXT-25).
- 23 more intake and web suites green (`intake_order*`, `web_*`, `cards_out`, `summary_step`, `outbox_end_states`, `web_chat_photos`).
- Expected failures: `request_no_reply` 52/53 (`td_int_56`, the D-6458 correction T719 makes); `architecture_migrations` `td_sec_10` names only `app/intake/src/photos.rs` `stage_prefix` (raw `query_scalar::<..>` from T718's work branch; D-6616). T736's draft replaces T718's raw, cross-schema `linked_live_trade` with the jobs API and an intake-only macro.
- **Regression from T760:** `intake_order_job_unsure` 16/18: `sms_two_job_precedence` and `web_two_job_precedence` (line 1083) get `["job_unsure", "coverage_count_one"]` for "Not sure" where T998's vectors require only `["job_unsure"]`. T760's "remaining linked jobs" coverage pass runs while the job-unsure clarification is open; with T736 alone the suite passes 18/18. T760 must not run that pass while a clarification is pending.
- `cargo clippy -D warnings`: clean except `request_no_reply.rs:539` `type_complexity` (T719's test). `cards_out_email` (T876) still needs T878's API to compile.
- No coverage tool here: T892's 95% branch floor is measured by its worker (`cargo llvm-cov --branch`).
