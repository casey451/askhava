# Hermes evidence bundle

The files here were selected from /home/casey/Work/hermes-review. Source paths and SHA-256 digests are listed in `SHA256SUMS.txt`.

## Laftly source observations

- `LAFTLY-review.md`: bounded human-checked review of archived `app/adapters/src/base.rs`, archive SHA-256 `f36dd9fdd596d5e3a20a285d737c48b5ac09e76958a1816aeb45228a9f7fc87e`, unknown Git revision. It reports no confirmed vulnerability and records two Hermes false-positive claims (timeout accumulation and brittle host suffix matching), plus one explicitly unconfirmed peak-memory question.
- `LAFTLY-checkpoint.md`: local checkout provenance and review procedure pinned at 2026-12-04 to commit `1c375262fbd7b208f04434b76581433ed9f0aeb2`. This predates current main.
- `laftly-preview-first-report.md`: original provisional Hermes preview report. It explicitly says the commit is unknown and identifies unresolved questions. Read alongside the correction above; do not promote its claims to confirmed findings.

## Synthetic capability evidence

`readiness-pilot/` is a synthetic seven-file Rust workspace. The independent grade records 3/3 planted contract violations supported and a clean control correctly not flagged, with exact citations. A separate 40-case synthetic confirmation reported precision 8/21, recall 8/20, citation accuracy 15/21. This is useful calibration evidence but is not production Laftly testing. The synthetic fixture source, findings, report, verifier, and citation/coverage receipts are included.

## Limits

This folder is a curated evidence packet, not a full export of all Hermes data or a security audit. It contains no claim that Hermes found the many repository automation issues. Those GitHub reports are indexed in the repository inventory and must be validated independently.
