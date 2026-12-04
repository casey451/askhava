# PLAN-WEBCHAT-FINAL — D-6342 checks and apply handoff

**PASS — static plan validator, zero errors. Not implementation or Gate C approval.**

Rebuilt on supplied repo with D-6334 already applied (910 existing tasks → 917). Replayed the output JSON deltas from the untouched baseline, including exact old/new goal replacements, inserted new tasks in specified order, appended D-6342, and validated the replay. 20 existing tasks edited, 7 added. T126, T127, T966, T971 and T972 byte-equivalent at parsed-task level; no upstream dependency removed. No product files, SQL, test drafts, prompt or plan lock changed in this handoff.

## Per edited/new task

New deps below means direct additions versus the supplied baseline; new tasks list all direct dependencies. Existing budgets unchanged. Goal length is Unicode character count.

| ID | Stage / type | Owns count | Budget files / lines | Goal chars | New direct deps |
|---|---|---:|---:|---:|---|
| T125 | 5 / audit | 1 | 1 / 600 | 2721 | — |
| T142 | 6 / cleanup | 6 | 6 / 400 | 1484 | T975, T976, T977, T978, T979, T980, T981 |
| T145 | 7 / gate | 0 | 0 / 0 | 2226 | T979 |
| T236 | 6 / build | 8 | 8 / 600 | 5332 | T977 |
| T237 | 6 / harness | 7 | 14 / 800 | 3402 | T975, T976, T977, T978, T979, T980, T981 |
| T238 | 6 / harness | 7 | 14 / 800 | 2342 | T975, T976, T977, T978, T979, T980, T981 |
| T239 | 6 / harness | 7 | 14 / 800 | 2723 | T975, T976, T977, T978, T979, T980, T981 |
| T242 | 6 / audit | 2 | 2 / 800 | 5177 | T979 |
| T299 | 6 / build | 7 | 7 / 600 | 5488 | T975, T976, T977 |
| T550 | 5 / audit | 1 | 1 / 600 | 2474 | — |
| T685 | 6 / build | 6 | 6 / 510 | 3194 | T977 |
| T742 | 6 / build | 5 | 5 / 600 | 5238 | T977 |
| T785 | 6 / harness | 9 | 9 / 800 | 5287 | T977 |
| T793 | 6 / build | 5 | 5 / 450 | 2098 | T977 |
| T821 | 6 / build | 4 | 4 / 380 | 2885 | T977 |
| T939 | 6 / build | 8 | 8 / 500 | 800 | T977 |
| T943 | 6 / build | 8 | 8 / 600 | 1171 | T978 |
| T947 | 6 / build | 10 | 10 / 600 | 1441 | T977 |
| T949 | 6 / build | 9 | 9 / 550 | 1017 | T977 |
| T950 | 6 / build | 8 | 8 / 440 | 1074 | T975, T976, T977 |
| T975 | 6 / build | 7 | 7 / 600 | 2222 | T057, T075, T517, T100, T103, T489, T593, T126, T595, T645, T646, T649, T866, T801, T856, T864, T858, T859, T901, T957, T127, T860 |
| T976 | 6 / build | 8 | 8 / 600 | 2078 | T057, T075, T089, T517, T100, T103, T489, T317, T449, T831, T593, T126, T595, T609, T645, T646, T649, T656, T866, T801, T856, T864, T858, T859, T860, T901, T975, T127 |
| T977 | 6 / harness | 7 | 7 / 450 | 1827 | T057, T075, T517, T100, T103, T489, T593, T126, T645, T646, T649, T656, T866, T801, T856, T864, T858, T859, T860, T901, T976, T478, T127, T980 |
| T978 | 6 / build | 3 | 3 / 350 | 1186 | T241, T057, T075, T922, T432, T517, T100, T570, T572, T277, T126, T482, T671, T673, T775, T728, T741, T823, T856, T865, T872, T875, T924, T977, T127 |
| T979 | 6 / harness | 1 | 1 / 600 | 1613 | T057, T075, T517, T100, T126, T978, T299, T943, T950, T127, T980, T981 |
| T980 | 6 / build | 3 | 3 / 250 | 763 | T126, T127, T976 |
| T981 | 6 / harness | 11 | 11 / 700 | 1336 | T126, T127, T977, T785 |

## Computed serial migration order

Computed using `scripts/validate_tasks.py::serial_order` on the replayed 917-task graph. All positions 1-based. Stage-5 reservations 0218–0225 retained, followed by:

| Serial position | Task | Authoritative filename |
|---:|---|---|
| 855 | T975 | `migrations/0226_intake_web_chat_challenge.sql` |
| 856 | T976 | `migrations/0227_intake_web_chat_browser_admission.sql` |
| 858 | T977 | `migrations/0228_businesses_source_codes.sql` |
| 859 | T236 | `migrations/0229_ai_call_budget.sql` |
| 868 | T685 | `migrations/0230_businesses_missed_cards_switch.sql` |
| 870 | T742 | `migrations/0231_ops_help_email_sender.sql` |
| 873 | T785 | `migrations/0232_payments_dispute_due_optional.sql` |
| 874 | T793 | `migrations/0233_messaging_email_quiet.sql` |
| 878 | T821 | `migrations/0234_consent_purge_start_help.sql` |
| 883 | T939 | `migrations/0235_portals_challenge_verify_sid.sql` |
| 889 | T947 | `migrations/0236_privacy_deletion_generation.sql` |
| 891 | T949 | `migrations/0237_messaging_replay_hold.sql` |

The first three rows of the renumber JSON use `old == new`: explicit reservations, not historical files to rename. New task entries already contain their authoritative acceptance sentence; apply idempotently. All nine existing owners add T977. Do not rename an applied or claimed migration. No live claim/database state was supplied.

## Serial/dependency proof


- T126: serial position 812.
- T127: serial position 813.
- T975: serial position 855.
- T976: serial position 856.
- T980: serial position 857.
- T977: serial position 858.
- T299: serial position 860.
- T785: serial position 873.
- T978: serial position 894.
- T943: serial position 895.
- T950: serial position 896.
- T981: serial position 898.
- T979: serial position 899.
- T237: serial position 905.

T975 → T976 → T980 → T977; T978 waits for T977; T981 waits for T977 and T785; T979 waits for T978, T980, T981, T299, T943 and T950. T550 and T125 explicitly report W01–W08 open and uncertified; no stage-5 dependency on stage-6 work. The specific Fable ordering is preserved: T299/T950 wait for W01–W07 core fixes, T943 waits for W08, T981 precedes T979; T979 closes the combined proof before war games and Gate C. A literal all-fixes-before-all-three alternate graph (adding T978 and T981 to all T299/T943/T950) was tested separately and fails V9 on T742, T821 and T947 with the mandated migration reservations. That alternate was **not** applied; if the broad wording is intended to supersede the explicit ordering, a new ruling/renumber is required.

## Explicit scope choices / limitations

- T976: after moving the template and W06 test into T980, the remaining seven paths are supplemented by `app/site/src/api.rs` as the eighth owned path, only if admission interface exports are needed. T980 owns exactly the three ruled paths (250 lines).
- T977: registry resides in businesses; the existing API module can host the path-qualified source_codes module declaration without widening to unowned lib.rs. This is an implementation option, not compiled proof. The later owner action is T981.
- T981: chosen harness type to legally preserve prior integration tests; 11 files/700 lines within harness limits. Dedicated owner source-code page and link, existing guarded owner router, signup registry check, shared API, identity-chain/scorecard fixture registration and new served tests. Existing `fb-havasu` and `oo` fixture values remain in disposable DB only; no production seed. Valid unknown signup code treated as absent optional attribution, malformed syntax retains existing refusal; owner may confirm this policy. No legacy repair task.
- Q1 expiry interpreted as absolute 1h from first admission and 24h from verification, rather than sliding inactivity; cookie loss or token rotation starts a new chat. Q2 missing-IP handling follows the ruling exactly.
- W06 wording “1,000 characters refused” in decision-text summary is reconciled with the original unchanged boundary controls: 1,000 Unicode scalars accepted; 1,001 refused. No change to expected outcomes.
- T236, T785 and T242 already exceed the requested 5,500-char goal cap. Exact original goal text is preserved, splitting at a sentence boundary and moving the verbatim tail into mandatory acceptance; no proof omitted, no budget change. The generator includes acceptance verbatim. T145 is a gate with no acceptance field: preservation language added via exact goal_replace instead.
- T977 and T981 are harness tasks because they own existing tests; Opus remains writer/reviewer. New test copies must be run unchanged first, with actual baseline reds recorded; historical run preceded T801. If later code eliminates a red or compilation fails, report it, do not fake results or weaken assertions.
- Runtime unknowns: provider generation/purpose binding, SQLx metadata, route guard/fixture plumbing, registry concurrency, actual signup/scorecard and signed ingress proofs, context size after regeneration and whether the implementation fits budgets. Stop at a PLAN GAP for needed unowned paths or overruns; Gate C remains blocked until real proof.

## Validator transcript

Command on extracted repo copy after replay and D-6342 append: `python scripts/validate_tasks.py`

```text
Tasks: 917
By type: audit 7, build 566, cleanup 9, docs 35, gate 8, harness 292
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 455, 6 101, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 813, claude-sonnet-5-5 96
Opus reviewer: 904
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 0
```

Additional static checks: JSON parsed; replay matched original task scope; 917 unique IDs and all seven new tasks matched the existing work-task key shape, phase 2/stage 6, T126/T127 ancestry and exact checks; all changed goals ≤ 5,500 characters; serial order complete; eight copied test drafts byte-identical to input. No Rust, SQL, browser, CI/Twin/Ally, network, live services, prompt regeneration or deployment run.

## Test draft SHA-256 (unchanged)

| Draft | SHA-256 |
|---|---|
| `webchat_w01_identity_race.rs.txt` | `fc9e8df5017381d4f5cb24a06fbe855cbdfd5250b5d3cf4e0ea73db2f652da94` |
| `webchat_w02_try_reservation.rs.txt` | `704d61403d80ae716001ea0138877913c7e319bbe6855c96573e59cf76c91023` |
| `webchat_w03_challenge_lifecycle.rs.txt` | `84f64d9779cceb20883db0432885600fa9ad7f4840ca4cdc5dac0c0e00060805` |
| `webchat_w04_bearer_binding.rs.txt` | `bd2577577deda7cf39b6960253109677e5a9d91f6b496ef2eb2975391f4fd21f` |
| `webchat_w05_admission.rs.txt` | `45a03a22853f0218435dd8389f57c1286041c523777a6901c392b3bfd6b05157` |
| `webchat_w06_field_limits.rs.txt` | `cdb1663d3bae9f2a76e6c45c92c1c8c4536b1b5e9ea56978673222f17959bafd` |
| `webchat_w07_source_code.rs.txt` | `e0b499ca0921a03313ff50409d9ad5c13768c0750156042bd46ce9c825515bec` |
| `webchat_w08_carrier_provenance.rs.txt` | `9c61e7390ebd25c55b715fb0770878309c1a3d46d2ccdbe0baae134e965472b1` |

## Apply instructions

1. Confirm current main/runner matches this supplied baseline (D-6334, 910 tasks) and no planned migration is applied/claimed. Do not overwrite newer plan changes. Preserve all existing decisions and exact task goal replacement preconditions.
2. Apply existing edits: exact `goal_replace.old` match then replace with `.new`; union deps/decisions; append acceptance with one space. Insert T979 immediately before T237; append T975, T976, T980, T977, T978, T981 in that order.
3. Apply renumber rows after inserting new tasks. Replace `old` in owns by `new`; union decisions; append acceptance only if not already present (first three reservations are identity mappings). Append D-6342 line to decisions once. Rulings/test drafts are already supplied; retain them and record actual source paths.
4. Regenerate plan prompts, lock and source digests using repo workflow. Re-run validator and actual context-budget checks; review and apply through normal owner/overseer workflow.
5. Workers copy original tests unchanged, record pre-fix run on their actual main, implement owned scope, and prove Ci/Twin/Ally. T979 reruns combined proof after later owners. No Gate C launch without all required proofs.

Historical evidence only: overseer run on 3cb8aef had 36 cases, 19 reds and 17 controls; no rerun in this static review.
