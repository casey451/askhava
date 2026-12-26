# Laftly / askhava diagnosis handoff

Snapshot: 2026-12-17 UTC  
Repository: https://github.com/casey451/askhava

## Start here

Read the repository's `AGENTS.md`, `CLAUDE.md`, and `BUILD_BRIEF.md` before diagnosing.

- [Hermes issue queue](hermes-issue-queue/README.md) is the complete Hermes-led local review ledger: 2,950 candidate findings from a pinned review, including 483 security-category entries. Hermes orchestrated the review; ChatGPT and/or DeepSeek adjudicated each item. Claude should work through every row in batches and update the progress ledger. Start from the [Claude Code prompt](hermes-issue-queue/CLAUDE-START.md).
- [GitHub issue inventory](issues-index.md) lists 170 repository issues (169 open, 1 closed). Those are separate from Hermes's candidate ledger and are not all Hermes findings.
- [Hermes evidence packet](hermes-evidence/README.md) contains the earlier bounded Laftly source review, its correction of two Hermes false positives, and synthetic Rust capability receipts.

## Diagnosis instructions

Treat every candidate as unverified until checked against current `main`. Follow the batch process in the Hermes queue, preserve each `L-####` ID, group duplicates by root cause, and record exact commit, source evidence, reproduction status, severity, and proposed fix. Keep the historical evidence and current-main conclusions separate. Do not change application code or close issues during diagnosis.

## Evidence limits

The full Hermes candidate ledger is pinned to commit `c689622aa5174f7c5047997243ecd85ce1d98c15` from 2026-12-04. The previous bounded source review used an archived preview with an unknown revision. These are historical snapshots; neither establishes that a candidate is a current defect. The synthetic capability results test planted examples, not production Laftly detection quality.

The bundle contains scoped Laftly review material only. It excludes unrelated local artifacts, credentials, mail, and raw reviewer correspondence. The raw local HTTP/browser penetration-test evidence was not copied; the included pentest reports state the scope and results.
