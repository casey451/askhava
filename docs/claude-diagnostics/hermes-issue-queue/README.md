# Hermes Laftly issue queue

**This is the full Hermes-led code-review candidate ledger**, separate from the 170 GitHub issues indexed in the parent folder. Hermes orchestrated the review; each item was decided by ChatGPT and/or DeepSeek through the review broker, as reflected in its `decision_status`. Snapshot is pinned to source commit `c689622aa5174f7c5047997243ecd85ce1d98c15` (2026-12-04); that commit is an ancestor of main at handoff time. The JSONL batches together contain every one of the 2950 unique Hermes finding records from `HermesBrain/projects/laftly/findings.jsonl`, each exactly once. No item is asserted to be a confirmed current defect.

## Scope and counts

| Dimension | Count |
|---|---:|
| Hermes candidate records | 2950 |
| Security category | 483 |
| Bug category | 674 |
| Reliability category | 1203 |
| Performance category | 279 |
| Quality category | 311 |
| High / medium / low / info | 3 / 548 / 2273 / 126 |

`Hermes severity` and `decision_status` are source labels, not current validation. Original decision-status counts: CROSS_CHECKED:AGREED_BATCH=1367, UNVALIDATED_LOW=861, CROSS_CHECKED:AGREED=391, CROSS_CHECKED:AGREED_VALIDITY=170, CROSS_CHECKED:AGREED_AFTER_DEBATE=90, CROSS_CHECKED:SINGLE_REVIEWER:chatgpt=39, CROSS_CHECKED:SINGLE_SEAT_G2=17, CROSS_CHECKED:SINGLE_SEAT=14, BOTH_FOUND=1. `UNVALIDATED_LOW` and single-reviewer/single-seat records need extra scrutiny. The historical seat audit is included separately and dates from 2026-12-08; it predates this ledger snapshot and must not be treated as a current adjudication of all 2950 entries.

## Work queue

Use [CLAUDE-START.md](CLAUDE-START.md) as the copy-and-paste instruction for Claude Code.

- `batch-index.csv` lists all 118 batches of up to 25 records, ordered high severity first, then security, bug, reliability, performance, quality, with stronger review statuses ahead of unvalidated leads within the same priority.
- `batches/batch-NNN.jsonl` contains each complete candidate record, including claim, impact, cited quote, evidence, proposed fix, verification suggestion, section, source commit, and Hermes review status. The absolute local `decision_dir` field was removed. Scanner-flagged example phone, email, address, and name literals were replaced with typed redaction markers; finding claims and source path/line citations remain. The exact examples remain in the local Hermes corpus.
- `triage-status.csv` starts every candidate at `PENDING`. Claude should update one row for every ID as it works, including duplicate and stale reports, and save a checkpoint after each batch.
- `reports/hermes-full-review-report.md` preserves the narrative report with private absolute local paths replaced by `[private local path]`.

## How Claude should process this

1. Read the parent diagnosis README and repository `AGENTS.md`, `CLAUDE.md`, and `BUILD_BRIEF.md`. Then read this file, the batch index, and the historical audit notes.
2. Record the current `main` SHA. Process batches in index order and never skip a candidate. For each ID, inspect the cited path/line at the pinned source commit and current main; trace callers, tests, and controls. Recheck claims even when prior reviewer seats agreed.
3. Give every ID a terminal disposition: `CONFIRMED_CURRENT`, `FIXED_OR_STALE`, `DUPLICATE`, `FALSE_POSITIVE`, `NOT_REPRODUCIBLE`, `NEEDS_MORE_EVIDENCE`, or `BLOCKED`. Add the current commit, root cause/duplicate group, evidence, impact, fix, and regression test or next step to `triage-status.csv`.
4. Keep test suggestions distinct from executed proof. The old proof ledgers are included under `historical/`: the first set contains 5 attempts (NOT_TESTABLE=1, PROVE_ERROR=4); the canary ledger contains 16 attempts (PROVE_ERROR=5, NOT_TESTABLE=3, PROVEN_BY_TEST=4, PROVE_REJECTED=3, NOT_REPRODUCED=1). These are historical and pinned to `c689622aa5174f7c5047997243ecd85ce1d98c15`. A receipt marked `PROVEN_BY_TEST` is still only proof for that pinned version; the generated test source was not present in the retained local artifacts.
5. Update `triage-status.csv` after each batch and write `triage-results/batch-NNN.md` with decisions, evidence, duplicates, and remediation. Keep a root-cause report linking each grouped result back to every original `L-####` ID. Continue from the first `PENDING` row after any session limit until none remain.
6. Diagnose only. Do not change application code, close repository issues, or disclose new vulnerabilities outside this repo without Casey's direction.

## Additional Hermes work

- `historical/documented-dependency-advisories.jsonl` contains 4 documented dependency advisories. Recheck each against current lockfiles, build reachability, and the documented project decision; do not treat a locked but unbuilt advisory as exploitable by default.
- The historical black-box penetration test found no confirmed exploitable vulnerability in its preview run. It recorded five strong controls and two unconfirmed code-review questions (sign-in send throttling and cross-business authorization); see the included report files. The raw local HTTP/browser evidence directory was not copied into this public repository.
- The GitHub issue inventory in the parent folder is separate. It includes repository issues regardless of author; it is not the Hermes finding count.

## Provenance and integrity

The manifest records the original source ledger SHA-256, byte size, pin, record count, export hashes, and transformation. `SHA256SUMS.txt` covers this folder's files. The original source report and review receipts remain on the local machine; private local paths are removed from this public handoff.
