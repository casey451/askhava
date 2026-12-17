# Hermes evidence and Claude diagnosis handoff

Snapshot: 2026-12-17 UTC  
Repository: https://github.com/casey451/askhava

## Start here

Read the repository's AGENTS.md, CLAUDE.md, and BUILD_BRIEF.md before diagnosing. The complete GitHub issue inventory is in [issues-index.md](issues-index.md): 170 issues, 169 open and 1 closed at snapshot time. Pull requests are excluded. The issue pages remain the canonical source for reports, comments, logs, commits, and workflow links; the index preserves every issue link, title, state, and label.

## What is included

- [issues-index.md](issues-index.md): paginated snapshot of every GitHub issue.
- [hermes-evidence/README.md](hermes-evidence/README.md): provenance and validation limits for the bundled Hermes artifacts.
- Bundled reports and receipts from a bounded older Laftly source review and synthetic Rust capability trials.

## Diagnosis instructions

1. Read each relevant issue body and discussion. Cluster reports by root cause and link every group to source items.
2. Treat issue reports and Hermes outputs as leads. Verify against the current repository default branch, current dependencies, CI, and exact cited paths before calling anything a current defect.
3. Record commit SHA, environment, commands, expected and actual results, and reproduction status. For security findings, establish attacker prerequisites, reachability, trust boundary, and impact.
4. Classify each lead as reproduced, fixed/stale, duplicate, unsupported, or blocked. Keep test suggestions separate from findings.
5. Propose minimal fixes and regression coverage. Do not change code or close issues during diagnosis.
6. Add a findings report with an evidence ledger linking each claim to issue/comment/commit/workflow evidence, and state the reviewed scope and gaps.

## Evidence limits

The Laftly source review in this bundle is from an archived preview with an unknown repository revision, and the Hermes checkpoint names a separate local checkout pinned to commit `1c375262fbd7b208f04434b76581433ed9f0aeb2` as of 2026-12-04. These are historical snapshots; do not treat them as proof about current main. The synthetic capability results demonstrate behavior on planted test cases, not detection quality on production code. No report here asserts a confirmed current vulnerability.

The underlying workspace contained unrelated artifacts. Only scoped Laftly and Rust-review evidence files were selected; no unrelated mail, caches, credentials, or raw private correspondence are included.
