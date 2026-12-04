# IMPL-AL and IMPL-AM run results (overseer, December 4, 2026, about 21:05Z)

One stack, each patch against the one before (PostgreSQL 16, every migration, live SQLx, `--test-threads=2`):

1. T718's work branch `claude/wip/T718-a1` merged with main e58b35b (clean);
2. `docs/handoff/drafts/IMPL-AK/T860.patch.txt`: IMPL-AK plus IMPL-AM part A (the four long functions split; behaviour unchanged), rustfmt, migration header;
3. `docs/handoff/drafts/IMPL-AL/T719.patch.txt`: IMPL-AL (T719 rebased), rustfmt, and one overseer change: `app/server/src/lib.rs` moves the two card-timer registrations into a new `register_card_timers` helper, because T719's added `register_request_wait` call took `register_handlers` to 56 lines (`lib.rs` is a shared path);
4. `docs/handoff/drafts/IMPL-AM/T876.patch.txt`: IMPL-AM part B (T876 rebased), its generated `NOT_UPDATE_TEXTS` entry for `cards_out_web_email` (TD-TXT-25), rustfmt.

Results with all four applied:

- `web_card_on_page` 18/18 (T860 after the split); 23 more intake and web suites green (`cards_out` 10, `intake_order*` 11 files including `intake_order_second_job` 50/50, `web_*`, `summary_step`, `outbox_end_states`).
- `request_no_reply` 52/53: only `td_int_56_list_does_not_restart_wait` fails at line 401, the stale zero-job LIST assertion D-6458 already tells T719 to correct (the code restarts the wait, as D-6458 requires).
- `architecture_migrations` 6/7: `td_sec_10` names only the two raw `query_scalar::<..>` calls in `order_dispatch.rs` and `photos.rs` from T718's work branch.
- `cargo clippy -D warnings` (intake, messaging, server, quotes, integration): clean except `request_no_reply.rs:539` `type_complexity` (T719's test) and `cards_out_email.rs`, which does not compile yet because it imports T878's `WebUpdateMark`, `has_web_update_mark`, `mark_web_update` and `store_web_update` (T876 depends on T878). T876's application code compiles and is clippy-clean; its tests were not run.
- `askhava-messaging` unit tests 65/66: `template_registry::every_kind_has_both_languages_and_begins_ask_hava` fails with `MissingValue { id: "cards_out_web", name: "followup" }`: T860's `cards_out_web` text uses a `{followup}` placeholder that the registry's sample values do not hold. T860 must fix it in its own files (for example, `cards_out_web` carrying the link variant with `{link}`, which the samples hold, and T876's `cards_out_web_email` the email variant), never by editing that test. The other new keys (`cards_out_web_email`, `request_reminder`, `request_closed_no_reply`) use only sample placeholders.
