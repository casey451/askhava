# PLAN-GATEC task drafting review

**Status: draft; do not claim until the scope gaps below are resolved.**

Snapshot only: no authoritative runner completion ledger was included. All historical task owners were checked conservatively; the overlap ledger includes completed and unfinished owners rather than pretending to know which are DONE. Exact/shared and directory prefix overlaps use the validator rule. Existing non-shared upstream owners are explicit deps; T237 and its descendants follow the new tasks via T237. Exact shared paths are reported but do not require ordering under the validator. No product source was edited or tests rerun.

Highest existing/reserved migration: 0230; assigned 0231 and 0232.

| id | group | owns count | deps (direct) | overlaps found and order | est. lines | risk |
|---|---|---:|---|---|---:|---|
| T942 | a Q02+Q03 | 9 | T046, T054, T057, T075, T100, T126, T157, T186, T246, T247, T287, T293, T295, T318, T340, T341, T342, T344, T361, T382, T402, T453, T517, T564, T582, T654, T664, T689, T927 | 27 earlier owners; 4 T237/downstream after; 12 shared owners (see ledger) | 650 | High: unauthorized quote/payment; verify auto-confirm path and ownership capacity. |
| T943 | b Q01 | 9 | T054, T055, T057, T063, T075, T100, T126, T134, T157, T187, T190, T197, T214, T246, T266, T287, T295, T318, T340, T341, T344, T361, T363, T371, T382, T402, T440, T441, T517, T564, T589, T654, T681, T689, T728, T741, T854, T863, T942 | 35 earlier owners; new T942 first; 4 T237/downstream after; 12 shared owners (see ledger) | 650 | High: seam/caller fan-out and transaction restructuring. |
| T944 | c Q04+Q05 | 8 | T052, T057, T075, T095, T100, T126, T203, T246, T294, T308, T384, T388, T393, T440, T441, T517, T608, T729, T846, T942 | 19 earlier owners; new T942 first; 4 T237/downstream after; 12 shared owners (see ledger) | 440 | Medium: localized receipt and stable numbering. |
| T945 | d R01 | 9 | T057, T066, T075, T083, T092, T100, T126, T257, T274, T276, T293, T314, T367, T381, T398, T517, T600, T722, T729, T745, T757, T785, T862, T925, T943 | 24 earlier owners; new T943 first; 4 T237/downstream after; 12 shared owners (see ledger) | 650 | High: source-to-hold transaction contract; layer composition may need a separate plan ruling. |
| T946 | e R02 | 8 | T038, T039, T040, T043, T048, T049, T050, T057, T075, T087, T092, T100, T126, T156, T181, T208, T251, T257, T274, T276, T315, T346, T367, T411, T448, T517, T600, T729, T745, T757, T804, T820, T856, T862, T870, T873, T899, T939, T945 | 37 earlier owners; new T945 first; 4 T237/downstream after; 12 shared owners (see ledger) | 500 | High: deletion completeness and hold-release liveness; durable deferred deletion may require an additional migration. |
| T947 | f R03+E01+E03 | 9 | T057, T075, T090, T092, T100, T126, T212, T257, T273, T274, T276, T354, T517, T600, T674, T729, T757, T862, T878, T892, T899, T906, T926, T945, T946 | 19 earlier owners; new T945, T946 first; 4 T237/downstream after; 9 shared owners (see ledger) | 780 | High: nine-file cap likely insufficient for all caller and E02 test edits; do not claim until resolved. |
| T948 | g R05 | 5 | T038, T039, T040, T043, T048, T049, T050, T057, T075, T092, T100, T126, T156, T181, T208, T251, T274, T367, T517, T745, T856, T873, T945, T946, T947 | 22 earlier owners; new T945, T946 first; 4 T237/downstream after; 10 shared owners (see ledger) | 320 | Medium: multi-job retention/liveness. |
| T949 | h B01 | 9 | T028, T029, T057, T075, T093, T094, T100, T110, T126, T178, T356, T447, T470, T481, T517, T573, T580, T730, T793, T817, T922, T923 | 22 earlier owners; 4 T237/downstream after; 11 shared owners (see ledger) | 550 | High: duplicate outbound texts; adjudication surface may need separate plan scope. |
| T950 | i B02 | 8 | T057, T075, T089, T100, T103, T126, T299, T317, T449, T489, T517, T593, T595, T645, T646, T649, T656, T801, T856, T858, T859, T860, T864, T866, T901, T939, T943, T945, T946, T948, T949 | 25 earlier owners; new T943, T945, T946, T948 first; 4 T237/downstream after; 12 shared owners (see ledger) | 440 | Medium/high: atomic two-bucket admission and trusted IP. |
| T951 | j B03 | 4 | T057, T075, T100, T126, T510, T517, T648, T765, T949 | 8 earlier owners; new T949 first; 4 T237/downstream after; 9 shared owners (see ledger) | 240 | Medium: restore verification, not demonstrated current grant corruption. |
| T952 | k B04 | 8 | T057, T075, T100, T109, T126, T206, T510, T517, T648, T765, T781, T949, T951 | 11 earlier owners; new T949, T951 first; 4 T237/downstream after; 9 shared owners (see ledger) | 340 | Medium: process-list credential exposure; blocked proof. |
| T953 | l Confirm GET | 8 | T057, T062, T075, T084, T100, T126, T132, T176, T189, T224, T232, T258, T260, T261, T263, T287, T335, T352, T359, T380, T405, T421, T440, T515, T517, T541, T623, T663, T664, T689, T746, T754, T810, T812, T854, T867, T871, T929, T936, T939, T942, T943, T946 | 40 earlier owners; new T946 first; 4 T237/downstream after; 9 shared owners (see ledger) | 400 | High: orphaned unconfirmed intent; no draft/red run supplied. |

## T237 dependency additions

```json
["T942", "T943", "T944", "T945", "T946", "T947", "T948", "T949", "T950", "T951", "T952", "T953"]
```

Append all twelve to existing T237 deps; do not replace existing dependencies.

## Exact overlap ledger

Each listed before-owner must precede the new task; each after-owner follows via the new T237 deps. Shared-path overlaps are exempt from graph exclusivity under scripts/validate_tasks.py:659-679, but serialize editing in practice.

### T942 (build)
- `app/quotes/src/quote_rules.rs`: before: T057, T075, T100, T126, T453, T517; after: T142, T237, T238, T239; shared: none.
- `app/quotes/src/intake.rs`: before: T046, T057, T075, T100, T126, T186, T247, T293, T342, T361, T517, T582, T927; after: T142, T237, T238, T239; shared: none.
- `app/quotes/src/api.rs`: before: none; after: none; shared: T044, T057, T075, T100, T126, T142, T237, T238, T239, T361, T384, T517.
- `app/picks/src/service.rs`: before: T054, T057, T075, T100, T126, T246, T287, T295, T318, T340, T341, T344, T361, T382, T402, T517, T564; after: T142, T237, T238, T239; shared: none.
- `app/picks/src/backup_choice.rs`: before: T057, T075, T100, T126, T157, T517; after: T142, T237, T238, T239; shared: none.
- `app/portals/src/confirm_moves.rs`: before: T057, T075, T100, T126, T517, T664; after: T142, T237, T238, T239; shared: none.
- `app/server/tests/qjcl_q02_current_eligibility.rs`: before: T057, T075, T100, T126, T517; after: T142, T237, T238, T239; shared: none.
- `app/server/tests/qjcl_q03_handyman_confirm.rs`: before: T057, T075, T100, T126, T517; after: T142, T237, T238, T239; shared: none.
- `app/quotes/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T943 (build)
- `app/picks/src/service.rs`: before: T054, T057, T075, T100, T126, T246, T287, T295, T318, T340, T341, T344, T361, T382, T402, T517, T564, T942; after: T142, T237, T238, T239; shared: none.
- `app/picks/src/backup_choice.rs`: before: T057, T075, T100, T126, T157, T517, T942; after: T142, T237, T238, T239; shared: none.
- `app/picks/src/confirm.rs`: before: T057, T063, T075, T100, T126, T157, T190, T197, T517, T681; after: T142, T237, T238, T239; shared: none.
- `app/portals/src/pick_flow.rs`: before: T055, T057, T075, T100, T126, T157, T187, T214, T246, T266, T363, T440, T441, T517, T589, T689, T854, T863; after: T142, T237, T238, T239; shared: none.
- `app/intake/src/text_pick_reply.rs`: before: T057, T075, T100, T126, T517, T728, T741; after: T142, T237, T238, T239; shared: none.
- `app/server/src/lib.rs`: before: none; after: none; shared: T009, T057, T075, T100, T126, T142, T237, T238, T239, T517, T849.
- `app/picks/src/api.rs`: before: none; after: none; shared: T057, T069, T075, T100, T126, T142, T237, T238, T239, T517.
- `tests/integration/tests/qjcl_q01_live_lookup.rs`: before: none; after: T237, T238, T239; shared: none.
- `app/picks/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T944 (build)
- `app/quotes/src/api.rs`: before: T942; after: none; shared: T044, T057, T075, T100, T126, T142, T237, T238, T239, T361, T384, T517.
- `app/portals/src/quote_page.rs`: before: T052, T057, T075, T095, T100, T126, T246, T308, T388, T393, T440, T441, T517, T729; after: T142, T237, T238, T239; shared: none.
- `app/portals/templates/quote_page.html`: before: T052, T057, T075, T095, T100, T126, T203, T294, T308, T384, T388, T393, T440, T441, T517, T608, T729, T846; after: T142, T237, T238, T239; shared: none.
- `app/intake/src/accepted_quote.rs`: before: T057, T075, T100, T126, T388, T517; after: T142, T237, T238, T239; shared: none.
- `app/messaging/src/accepted_quote_email.rs`: before: T057, T075, T100, T126, T388, T517; after: T142, T237, T238, T239; shared: none.
- `tests/integration/tests/qjcl_q04_receipt_number.rs`: before: none; after: T237, T238, T239; shared: none.
- `tests/integration/tests/qjcl_q05_receipt_facts.rs`: before: none; after: T237, T238, T239; shared: none.
- `app/quotes/CLAUDE.md`: before: T942; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T945 (build)
- `app/payments/src/disputes.rs`: before: T057, T066, T075, T100, T126, T314, T381, T517, T722, T785, T925; after: T142, T237, T238, T239; shared: none.
- `app/payments/src/purge.rs`: before: T057, T075, T092, T100, T126, T367, T517, T785; after: T142, T237, T238, T239; shared: none.
- `app/businesses/src/complaints.rs`: before: T057, T075, T083, T100, T126, T293, T398, T517, T600; after: T142, T237, T238, T239; shared: none.
- `app/businesses/src/complaint_holds.rs`: before: T057, T075, T092, T100, T126, T517, T600; after: T142, T237, T238, T239; shared: none.
- `app/privacy/src/purge.rs`: before: T057, T075, T092, T100, T126, T257, T274, T276, T517, T600, T729, T757, T862; after: T142, T237, T238, T239; shared: none.
- `app/intake/src/purge.rs`: before: T057, T075, T092, T100, T126, T274, T367, T517, T745; after: T142, T237, T238, T239; shared: none.
- `app/server/src/lib.rs`: before: T943; after: none; shared: T009, T057, T075, T100, T126, T142, T237, T238, T239, T517, T849.
- `tests/integration/tests/retention_r01_hold_handoff.rs`: before: none; after: T237, T238, T239; shared: none.
- `app/intake/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517, T787.

### T946 (build)
- `app/intake/src/purge.rs`: before: T057, T075, T092, T100, T126, T274, T367, T517, T745, T945; after: T142, T237, T238, T239; shared: none.
- `app/intake/src/models.rs`: before: T038, T039, T040, T043, T048, T049, T050, T057, T075, T100, T126, T156, T181, T208, T251, T517, T745, T856, T873; after: T142, T237, T238, T239; shared: none.
- `app/intake/src/api.rs`: before: none; after: none; shared: T038, T057, T075, T100, T126, T142, T237, T238, T239, T517, T935.
- `app/portals/src/data_download.rs`: before: T057, T075, T087, T100, T126, T315, T346, T411, T448, T517, T804, T820, T870, T939; after: T142, T237, T238, T239; shared: none.
- `app/privacy/src/purge.rs`: before: T057, T075, T092, T100, T126, T257, T274, T276, T517, T600, T729, T757, T862, T945; after: T142, T237, T238, T239; shared: none.
- `app/server/tests/retention_r02_explicit_delete.rs`: before: T057, T075, T100, T126, T517; after: T142, T237, T238, T239; shared: none.
- `app/intake/CLAUDE.md`: before: T945; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517, T787.
- `app/portals/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T947 (build)
- `app/privacy/src/conversation_email.rs`: before: T057, T075, T100, T126, T517, T862; after: T142, T237, T238, T239; shared: none.
- `app/privacy/src/photos.rs`: before: T057, T075, T090, T100, T126, T273, T354, T517, T674, T926; after: T142, T237, T238, T239; shared: none.
- `app/privacy/src/media_fetch.rs`: before: T057, T075, T100, T126, T212, T517; after: T142, T237, T238, T239; shared: none.
- `app/privacy/src/purge.rs`: before: T057, T075, T092, T100, T126, T257, T274, T276, T517, T600, T729, T757, T862, T945, T946; after: T142, T237, T238, T239; shared: none.
- `migrations/0231_privacy_deletion_generation.sql`: before: T057, T075, T100, T126; after: T142, T237, T238, T239; shared: none.
- `tests/integration/tests/retention_r03_photo_write.rs`: before: none; after: T237, T238, T239; shared: none.
- `app/server/tests/fence_e01_lifecycle.rs`: before: T057, T075, T100, T126, T517; after: T142, T237, T238, T239; shared: none.
- `tests/integration/tests/fence_e03_idempotence.rs`: before: none; after: T237, T238, T239; shared: none.
- `app/privacy/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T948 (build)
- `app/intake/src/purge.rs`: before: T057, T075, T092, T100, T126, T274, T367, T517, T745, T945, T946; after: T142, T237, T238, T239; shared: none.
- `app/intake/src/models.rs`: before: T038, T039, T040, T043, T048, T049, T050, T057, T075, T100, T126, T156, T181, T208, T251, T517, T745, T856, T873, T946; after: T142, T237, T238, T239; shared: none.
- `app/jobs/src/purge_events.rs`: before: T057, T075, T092, T100, T126, T367, T517; after: T142, T237, T238, T239; shared: none.
- `tests/integration/tests/retention_r05_sibling_contact.rs`: before: none; after: T237, T238, T239; shared: none.
- `app/intake/CLAUDE.md`: before: T945, T946; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517, T787.

### T949 (build)
- `app/recovery/src/replay.rs`: before: T057, T075, T100, T110, T126, T517; after: T142, T237, T238, T239; shared: none.
- `app/messaging/src/replay_sent.rs`: before: T057, T075, T100, T126, T481, T517; after: T142, T237, T238, T239; shared: none.
- `app/messaging/src/models.rs`: before: T028, T029, T057, T075, T093, T094, T100, T126, T178, T356, T470, T517, T573, T580, T793, T922, T923; after: T142, T237, T238, T239; shared: none.
- `app/messaging/src/service.rs`: before: T028, T057, T075, T100, T126, T178, T356, T447, T517, T573, T580, T730, T817, T923; after: T142, T237, T238, T239; shared: none.
- `app/messaging/src/api.rs`: before: none; after: none; shared: T028, T057, T075, T100, T126, T142, T237, T238, T239, T517, T923.
- `migrations/0232_messaging_replay_hold.sql`: before: T057, T075, T100, T126; after: T142, T237, T238, T239; shared: none.
- `tests/integration/tests/bsac_b01_replay_hold.rs`: before: none; after: T237, T238, T239; shared: none.
- `app/messaging/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.
- `app/recovery/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T950 (build)
- `app/site/src/chat.rs`: before: T057, T075, T100, T126, T299, T489, T517, T593, T646, T649, T656, T801, T859, T860, T864, T866; after: T142, T237, T238, T239; shared: none.
- `app/server/src/chat_codes.rs`: before: T057, T075, T100, T126, T489, T517, T593, T595, T646, T649, T801, T859, T864, T866; after: T142, T237, T238, T239; shared: none.
- `app/server/src/lib.rs`: before: T943, T945; after: none; shared: T009, T057, T075, T100, T126, T142, T237, T238, T239, T517, T849.
- `app/intake/src/web_chat.rs`: before: T057, T075, T100, T103, T126, T299, T517, T645, T649, T801, T856, T858, T864, T866, T901; after: T142, T237, T238, T239; shared: none.
- `app/intake/src/limits.rs`: before: T057, T075, T089, T100, T126, T317, T449, T517; after: T142, T237, T238, T239; shared: none.
- `app/server/tests/bsac_b02_code_send_limits.rs`: before: T057, T075, T100, T126, T517; after: T142, T237, T238, T239; shared: none.
- `app/intake/CLAUDE.md`: before: T945, T946, T948; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517, T787.
- `app/site/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T951 (build)
- `app/recovery/src/restore.rs`: before: T057, T075, T100, T126, T517, T648; after: T142, T237, T238, T239; shared: none.
- `tests/recovery/tests/bsac_b03_restore_grants.rs`: before: none; after: none; shared: none.
- `app/recovery/NOTES.md`: before: T057, T075, T100, T126, T510, T517, T765; after: T142, T237, T238, T239; shared: none.
- `app/recovery/CLAUDE.md`: before: T949; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T952 (build)
- `app/recovery/src/backup.rs`: before: T057, T075, T100, T109, T126, T517, T765, T781; after: T142, T237, T238, T239; shared: none.
- `app/recovery/src/restore.rs`: before: T057, T075, T100, T126, T517, T648, T951; after: T142, T237, T238, T239; shared: none.
- `app/recovery/src/service.rs`: before: T057, T075, T100, T126, T206, T517; after: T142, T237, T238, T239; shared: none.
- `app/recovery/src/api.rs`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.
- `app/recovery/src/tests/mod.rs`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.
- `app/recovery/src/tests/bsac_b04_command_args.rs`: before: T057, T075, T100, T126, T517; after: T142, T237, T238, T239; shared: none.
- `app/recovery/NOTES.md`: before: T057, T075, T100, T126, T510, T517, T765, T951; after: T142, T237, T238, T239; shared: none.
- `app/recovery/CLAUDE.md`: before: T949, T951; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

### T953 (build)
- `app/portals/src/confirm_pay.rs`: before: T057, T075, T084, T100, T126, T132, T224, T232, T261, T421, T440, T517, T541, T664, T746, T754, T810, T812, T854, T871, T929, T936, T939; after: T142, T237, T238, T239; shared: none.
- `app/payments/src/charge.rs`: before: T057, T062, T075, T100, T126, T132, T189, T263, T287, T359, T517, T623; after: T142, T237, T238, T239; shared: none.
- `app/payments/src/payment_hold.rs`: before: T057, T075, T100, T126, T517, T663, T867; after: T142, T237, T238, T239; shared: none.
- `app/payments/src/intent_http.rs`: before: T057, T075, T100, T126, T132, T260, T517; after: T142, T237, T238, T239; shared: none.
- `app/adapters/src/payments.rs`: before: T057, T075, T100, T126, T132, T176, T258, T260, T335, T352, T380, T405, T515, T517, T541, T689, T929; after: T142, T237, T238, T239; shared: none.
- `app/server/tests/confirm_get_ended_intent.rs`: before: T057, T075, T100, T126, T517; after: T142, T237, T238, T239; shared: none.
- `app/portals/CLAUDE.md`: before: T946; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.
- `app/payments/CLAUDE.md`: before: none; after: none; shared: T057, T075, T100, T126, T142, T237, T238, T239, T517.

## Rulings and claim blockers

- D-6304 (decisions.md:3205) explicitly supersedes the category-level D-4897 rule for lawful handyman mode; no new policy conflict if the exception is narrow. CR-QJCL/RULINGS.md:5-10 governs deletion and sibling retention; R06 remains accepted D-5553 policy, R04 stays out pending a compiling red test. D-6322 (decisions.md:3208) supersedes provisional B02 thresholds and assigns E02 caller to T878/T892; E02 privacy boundary belongs in T947. D-6305 (decisions.md:3206) is a GET-only cleanup; no test file or run result was provided for it.
- Q01 stand-in: RULINGS.md item 6 explicitly requires a separate harness task if `stand_ins/` needs a change. The draft instead uses a local fake LicenseSource at a production seam. If contract testing requires edits to `stand_ins/`, reserve a separate harness id and order it before T943; do not add a protected path to this build. No other required protected-path edit is established. The current layers do not permit arbitrary new edges; source-to-hold composition must remain module-owned, and any needed kit/layers.json change requires separate approval/harness work.
- T942/T943: common call graph includes auto-confirm, backup promotion and text/page composition. Nine-file cap means the draft cannot guarantee ownership of all affected callers/docs before design is pinned. If callers or existing integration tests must change, reserve a follow-up or increase scope explicitly.
- T945: businesses cannot call privacy in kit/layers.json. Do not add a forbidden edge or cross-schema SQL; verify source fence composition and lock order with T925 before claim.
- T946: durable deferred deletion for held answer/property rows may need a schema change if existing task/recheck state cannot represent explicit-delete intent. Reserve a new migration only after resolving this, not by assuming an existing queue suffices.
- T947: nine paths already used. The full lifecycle fence may need intake admission, server composition, privacy API exports, additional vault writers, existing test callers and a standalone E02 regression file. The E02 draft is a read pointer; only owned in-file equivalent tests can be added without an ownership amendment. Do not treat this as complete scope. Verify all write paths, including screened/concept photos and child stop; if required split/expand with Fable.
- T949: durable recovery hold needs a reviewed operator adjudication path and claim guards; if additional status/retry files are needed, request ownership rather than silently using generic blocked status.
- T952: no exact TD row for command argv credential variants found; tests array empty, explicit acceptance.
- T953: no ahead-written GET test exists. A new red-first test is required; confirm whether provider adapter supports cancellation and whether additional payment/adapters files need ownership. No fictitious main run citation.
- The supplied validator requires `recovery` for T949/T951/T952 despite the brief-defined five-area vocabulary; these entries include it to pass. It also limits build tasks to 600 changed lines and six TD rows. T942/T943/T945 (650 estimated) and T947 (780 estimated) carry 600-line ceilings in JSON, not falsely reduced estimates: if more is needed, obtain a split or approved budget exception before claim. T942 retains six most relevant TD rows; TD-LIC-09/29 remain additional verification references. D-5956 appears in D-6322 at decisions.md:3208, but no standalone entry was found in this snapshot; cited via D-6322. All budgets are estimates; context_pct is not a measured value. No live completion state, CI result, or claimability is asserted. Shared docs paths are listed only where a primary crate doc fits; remaining affected crate docs must be reconciled with the under-ten-files rule before claim.

## Temporary merged-graph validator output

```text
Tasks: 893
By type: audit 7, build 561, cleanup 9, docs 35, gate 8, harness 273
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 443, 6 89, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 789, claude-sonnet-5-5 96
Opus reviewer: 880
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 0
```
