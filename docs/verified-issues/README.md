# Verified issues — remediation handoff

This folder is reserved for documentation only. No application code or tests are modified here. A candidate is not a confirmed defect merely because it appears in a prior review.

## Completed review status

| Verdict | High | Medium | Low | Info | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| VALID | 0 | 0 | 0 | 0 | 0 |
| ALREADY_FIXED | 0 | 0 | 0 | 0 | 0 |
| NOT_A_BUG | 0 | 0 | 0 | 0 | 0 |
| DUPLICATE | 0 | 0 | 0 | 0 | 0 |
| UNSURE | 0 | 0 | 0 | 0 | 0 |

- Last L-ID checked: none
- Last completed batch push: none
- Status: documentation setup only; no findings have been adjudicated.

## Fix-ready report template

- **L-ID / title:** original tracking identifier and concise defect description
- **Severity and confidence:** prior label, reviewed label, and material assumptions
- **Affected behavior:** intended behavior compared with observed or source-established behavior
- **Evidence:** relevant source revision and safe code references, distinguishing source inspection from executed tests
- **Scope:** affected components, relevant caller or dependency context, and conditions that remain unverified
- **Remediation:** files or components that should change, the intended contract or invariant, and a bounded implementation recommendation
- **Regression-test objective:** expected behavior before and after the correction; record actual execution separately from a proposed test
- **Sensitive impact:** whether security, money, privacy, or text consent is affected
- **Related IDs:** known duplicate or shared-root-cause references, when established
- **Acceptance criteria:** what must be true before the fix can be considered complete

Keep sensitive security details and actionable exploitation or reproduction instructions out of this public repository; use an appropriately restricted owner-controlled review channel for details that should not be public. Ordinary software defects can be described in detail.

A completed report should minimize repeat investigation for the eventual implementer, without presenting uncertain claims as verified facts. Checkpoint only whole reviewed items, and count a batch only after its documentation is complete.
