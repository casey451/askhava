# TESTS-18 — T927 / T929 handoff

**Status:** test drafts only, based on the supplied snapshot. No application or pre-existing test files modified. 15 test functions (8 T927, 7 T929). No cargo/rustc/rustfmt/psql executable is available here, so no compile, format, database execution, baseline red/green, or Ci/Twin/Ally results are claimed. Run rustfmt and compile/test before fixing main. All SQL is literal; all contacts, cards and payment responses are fake. No `#[ignore]`.

## Test matrix

Paths abbreviated: **Q** = `tests/integration/tests/quote_edit_lock_race.rs`; **C** = `tests/integration/tests/card_fingerprint_free_win.rs`. Expected results are post-fix assertions; baseline behavior is a static prediction, not a measured result.

| task | test fn | requirement or vector | path driven | expected | notes |
|---|---|---|---|---|---|
| T927 | `td_pick_63_pick_first_refuses_edit` | M02, PICK-051, FEE-005 | Q: `submit_quote_with_facts` vs `page_pick` | waits; `EditClosed`, $400 quote/facts retained, $25 stored fee | predicted red |
| T927 | `td_pick_63_pick_first_refuses_ai_edit` | M02 AI-read writer | Q: same, `ai_read=true` | waits; `EditClosed`; old confirmed quote/facts and fee retained | predicted red; handles a racer ending before blocking |
| T927 | `td_pick_63_confirm_first_refuses_new_quote` | M02, PICK-001 | Q: first submission vs job move AwaitingConfirm→PaymentPending | waits; `NotTaking`; no quote/facts | predicted red |
| T927 | `td_pick_63_confirm_first_refuses_new_ai_quote` | M02, AI first submission | Q: same, `ai_read=true` | waits; `NotTaking`; no quote/facts | predicted red |
| T927 | `td_pick_63_edit_first_pick_uses_new_price` | FEE-005, reverse race order | Q: writer then waiting `page_pick` | pick waits; $1600 quote and $199 fee | control/pin |
| T927 | `td_pick_63_uncontended_edit_saves` | PICK-051, TD-PICK-63 | Q: shared writer | $1600 edit and replacement facts saved | control/pin |
| T927 | `td_pick_63_new_quote_first_then_confirm` | PICK-001, reverse race order | Q: writer then waiting job move | new quote stays; Confirm's job move succeeds | control/pin |
| T927 | `td_pick_63_close_first_refuses_new_quote` | PICK-001, final move | Q: writer vs QuotesReady→Closed | waits; refuses; no new quote | predicted red |
| T929 | `td_fee_08_same_card_only_one_free_win` | M01, FEE-011/012/014 | C: actual Confirm route → SetupIntent → card read → later Confirm and charge | same digest on both businesses; one fingerprint claim, one $0 ledger row and one $25 charge on the two ordinary jobs; no logs | predicted red; fee-free catalog fixture before wins; no preinserted fingerprint |
| T929 | `td_fee_08_distinct_cards_each_get_win` | FEE-011, distinct cards / identical last four | C: real Confirm save and later Confirm | distinct digest claims; both get one $0 win | waiver control; digest assertion predicted red |
| T929 | `td_fee_08_no_card_confirm_and_other_keys_still_gate` | FEE-036, revised ruling 3, FEE-011 | C: Confirm alone; shared owner-name key | first confirms with no method; second no waiver, then pays $25 on card submission without save; no stored fingerprint | control/pin |
| T929 | `td_fee_08_late_shared_card_records_without_charge` | M01 late duplicate after two permitted no-card wins | C: Confirm-alone wins, subsequent real Confirm save | both keys recorded; first claim retained; two prior $0 wins unchanged; no retroactive charges or sensitive logs | predicted red; BLOCKED exact owner-review assertion (see below) |
| T929 | `td_fee_08_changed_card_records_new_and_keeps_old_key` | FEE-014, D-1422 historical keys | C: $0 Confirm change with fresh step-up | new digest recorded, old digest retained; no charge or leak | predicted red |
| T929 | `td_fee_08_paid_new_card_records_charge_fingerprint` | FEE-014, FEE-011 | C: ordinary win then paid Confirm with save | $25 charged once; charge-read digest recorded/claimed, no leak | predicted red |
| T929 | `td_fee_08_paid_change_records_charge_fingerprint` | FEE-014, D-1422 | C: first win with save, paid Confirm change with fresh step-up | $25 charged once; both old and new keys kept, new key claimed, no leak | predicted red |

## Ambiguities and limitations for the worker

- `kit/prompts/T929.md:9,11` and `docs/handoff/drafts/CR-COMMS/RULINGS.md:12`: late duplicate must be flagged for owner review but no alert kind/subject or review table is named. Test is written through persistence/no charge, with a `// BLOCKED` comment where exact durable review assertion belongs. Choose the contract within owned paths and add the exact positive assertion and non-duplicate negative control. Do not treat this vector as complete until then.
- `kit/prompts/T929.md:9` allows a separate read or constructor but forbids breaking existing `CardFacts` literals. T929's new interface is unspecified; the test's `Approval` delegates to the current public adapter just as `app/server/src/lib.rs:433–475` does. If a separate trait read is introduced, extend test forwarding to it. **Potential PLAN GAP:** `app/server/src/lib.rs:459–462` (server's production `StripeApproval::read_card`) is outside T929's owns; if the chosen API requires changing that implementation, obtain ownership rather than working around it. No implementation change attempted.
- `kit/prompts/T928.md:9,11` describes the stand-in response shape and permits a test helper or a known pair of fake methods; T928's implementation is absent from this snapshot. C uses a local Axum loopback fixture with the exact specified Stripe payment-method/charge JSON shape and the real `StripePayments` adapter and real Confirm route, not a fake `CardFacts` or preinserted fingerprint. This does **not** verify T928's Python stand-in contract. After T928 lands, run `tests/contract/test_stripe_card_fingerprint.py` and verify the end-to-end fixture against the landed stand-in if required. The new seam/actual stand-in identifiers cannot be inferred from the package.
- `kit/prompts/T929.md:11`: “before its own $0 Confirm” means before the attempted free win, not requiring a card for $0. The tests locally toggle the fixture's existing HVAC job type `fee_free` flag just inside the early pick transaction and restore it before commit; no production catalog change. This uses the real fee-at-pick resolver and avoids consuming a free win during the initial save. Distinct fake homeowner contacts are created for all jobs.
- `docs/test-design.md:148` already has launch-window and other-entity vectors in `tests/integration/tests/free_wins.rs` (including shared-key transaction race and late-key controls); `docs/test-design.md:465` has quote facts storage vectors in `quote_facts_store.rs`. Those files are unowned and unchanged. New tests target the missing producer and live writer rather than duplicate all pre-existing coverage. The older original ruling 3 is explicitly superseded by line 12; no card-first policy introduced.
- `kit/prompts/T927.md:9,11`: Confirm race drives the named job status transition under the real jobs API; pick race drives the real `page_pick` inside A's transaction. PID-specific `pg_blocking_pids` observation has a 15-second diagnostic bound and yields rather than sleeps. If the configured SQLx pool is limited to two connections, increase the test pool capacity for the observation connection. No race result has been measured.
- Test-only fixtures use current-day ROC lists, the sign-in and request setup patterned after `saved_card.rs`, and real business sign-up key handoff. The loopback fixture does not try to emulate the full vendor or webhook; ledger assertions use the synchronous charge-success path. The log capture uses the repository's thread-local capture (not an assertion about all background logs).

## Run on unchanged main first

From repository root with the pinned Rust toolchain and migrated PostgreSQL, using the repo's normal SQLx configuration:

```sh
cargo fmt --all -- --check
cargo test -p askhava-integration --test quote_edit_lock_race -- --test-threads=2
cargo test -p askhava-integration --test card_fingerprint_free_win -- --test-threads=2
```

Format the two new files before the format check (do not modify unowned files). If the first run exposes fixture/compilation issues, correct those without weakening any intended assertion; retain any vector that passes on unchanged main as a pin, and log it as instructed. Apply production fixes only after reproducing the relevant red vectors; re-run the same tests and the relevant existing TD rows, then Ci, Twin, Ally. No gate sign-off is implied by this handoff.
