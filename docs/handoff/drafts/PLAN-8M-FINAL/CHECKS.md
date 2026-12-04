# PLAN-8M-FINAL — validation and commit handoff

**Verdict: PASS static repository validation; conditional runtime proof and Opus review remain.**

The input snapshot contains 895 tasks, and the amended candidate has 904. No application code or actual SQL migration was changed. D-6327 is the only new decision number. The validator was run on the candidate with D-6327 appended to the extracted snapshot’s decisions file.

## Check table

| Task | Owns (≤10) | Lines budget (≤600) | Goal chars (≤5,500) | New direct deps | Requested limits |
|---|---:|---:|---:|---|---|
| T222 | 2 | 600 | 3,917 | T955, T957 | PASS |
| T850 | 2 | 150 | 1,133 | — | PASS |
| T851 | 2 | 600 | 2,806 | T955 | PASS |
| T852 | 1 | 450 | 1,965 | — | PASS |
| T853 | 1 | 500 | 2,133 | — | PASS |
| T533 | 1 | 500 | 5,129 | T956 | PASS |
| T532 | 1 | 600 | 2,158 | — | PASS |
| T119 | 4 | 600 | 5,374 | T955, T963, T964 | PASS |
| T237 | 7 | 800 | 3,402 | T958, T959, T960, T961, T962 | Existing exception: lines |
| T955 | 3 | 350 | 1,191 | T920, T928, T861, T536 | PASS |
| T956 | 3 | 250 | 1,007 | T915, T928 | PASS |
| T957 | 3 | 250 | 825 | T036, T057, T075, T517, T100, T936 | PASS |
| T958 | 5 | 450 | 551 | T299, T955, T119, T532, T533, T852, T853, T131, T133, T134, T380, T381 | PASS |
| T959 | 5 | 350 | 527 | T853, T678, T687, T731, T532, T533 | PASS |
| T960 | 6 | 450 | 528 | T959, T678, T853, T533, T532, T735, T792, T793, T900 | PASS |
| T961 | 3 | 250 | 487 | T960, T958, T222 | PASS |
| T962 | 4 | 350 | 548 | T119, T939, T958 | PASS |
| T963 | 1 | 20 | 393 | T101, T102, T216, T609 | PASS |
| T964 | 3 | 180 | 649 | T956, T928, T497 | PASS |
| T236 | 8 | 600 | 6,329 | — | Existing exception: goal |
| T685 | 6 | 510 | 3,338 | — | PASS |
| T742 | 5 | 600 | 5,373 | — | PASS |
| T785 | 9 | 800 | 7,542 | — | Existing exception: lines, goal |
| T793 | 5 | 450 | 2,233 | — | PASS |
| T821 | 4 | 380 | 3,023 | — | PASS |
| T939 | 8 | 500 | 942 | — | PASS |
| T947 | 10 | 600 | 1,582 | — | PASS |
| T949 | 9 | 550 | 1,152 | — | PASS |

All nine new tasks and the eight original journey edits meet the requested limits. T237 already has an 800-line harness budget; T236 and T785 already exceed the requested goal cap (T785 also has an 800-line budget). Renumbering adds only the required closing sentence and decision reference; no existing history is shortened. The existing validator permits these pre-existing exceptions. Declared budget is not a measured implementation diff or context window.

## Migration serial order

| Task | Migration |
|---|---|
| T877 | `migrations/0220_privacy_update_email_web_chat.sql` |
| T860 | `migrations/0221_intake_page_notice.sql` |
| T863 | `migrations/0222_picks_code_email.sql` |
| T901 | `migrations/0223_intake_web_chat_age_stop.sql` |
| T936 | `migrations/0224_portals_confirm_challenge.sql` |
| T957 | `migrations/0225_licensing_full_class.sql` |
| T236 | `migrations/0226_ai_call_budget.sql` |
| T685 | `migrations/0227_businesses_missed_cards_switch.sql` |
| T742 | `migrations/0228_ops_help_email_sender.sql` |
| T785 | `migrations/0229_payments_dispute_due_optional.sql` |
| T793 | `migrations/0230_messaging_email_quiet.sql` |
| T821 | `migrations/0231_consent_purge_start_help.sql` |
| T939 | `migrations/0232_portals_challenge_verify_sid.sql` |
| T947 | `migrations/0233_privacy_deletion_generation.sql` |
| T949 | `migrations/0234_messaging_replay_hold.sql` |

All nine renumbered old filenames and their target filenames are absent in the supplied migrations directory; latest physically present migration is 0217. The package lacks .git, live database and runner state, so release/applied status outside this snapshot cannot be independently confirmed. Verify live main/runner/DB before commit; never renumber an applied migration.

## Validation transcript

```text
Tasks: 904
By type: audit 7, build 563, cleanup 9, docs 35, gate 8, harness 282
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 449, 6 94, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 800, claude-sonnet-5-5 96
Opus reviewer: 891
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 0
```

## Apply instructions

1. Review `D-6327.md`, the three JSON delta files, and the exact full `candidate-tasks.json`. On unchanged 0499d80 plan baseline (as named by Fable), the candidate represents the combined edits. Do not overwrite a newer live plan: reconcile deltas if it changed.
2. Append decision to docs/decisions.md. For each existing edit append acceptance (space separator), add unique deps/decisions, and apply exact goal replacement once. For each renumber change owns only, append closing sentence to goal and D-6327 to decisions; preserve historic references. Insert phase-2 new tasks immediately before T237 and append stage-5 tasks in listed relative order, or use the candidate as-is.
3. Re-run `python scripts/validate_tasks.py` after installing candidate, regenerate prompts/derived plan artifacts using repository plan workflow, check lock and runner state, inspect changed-file/context budgets and submit to Opus for money/privacy/consent review. No CI, browser, provider, DB, live repo or runtime tests were executed here.
4. Do not claim a journey when real original Confirm, charge, consent or in-scope privacy proof is absent. Q2 may still require a trace-specific stage-5 predecessor; exact ownership cannot be established before landed upstream trace. T964 is a conditional stage-5 harness reservation: use existing deterministic fault if proven, else implement bounded seam. T963 is the 20-line banner micro-task because the snapshot has T609 polish and its historical decision but lacks authoritative current merge/claim state; if an existing owner is still open, fold into that owner by explicit plan change and adjust T119 dep.
5. Q3 is conditional on the actual served form. The supplied template lacks the box and the action-link POST model expects certification. The stage-5 cap pair must still be proven through the real form; if missing certification prevents this, do not claim a cap result or use a hidden POST; report conflict for ruling and preserve T959. Sentry and AI-stub capture are deferred, not passed. Every logged residual remains open until its named stage-6 task closes it, before T237 and Gate C.

## Scope decisions

T850 is a seed harness rather than a full journey; its M04 amendment records the narrowed proof contract without adding a needless dependency or ownership. T959–T962 have bounded ownership; if pre-claim trace exposes a path outside ownership, obtain explicit plan change rather than edit it. T956 retains stand_ins/server.py because its current authenticated HTTP control exposes only last code, not scoped attempts; the new endpoint is fake-only. T957 depends on T936 to pin the serial migration predecessor. All new stage-6 work is ordered before T237; the validator also checked ownership and the dependency graph.
