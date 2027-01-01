# DRAFTS-20 — handoff summary

Static pre-claim drafts, not implementation or acceptance proof. Eight requested drafts; estimates are judgment, not measured. READY conditional = claim only after dependencies and gap checks; HOLD = explicit blocker or final-base gate.

| Task | Status | PLAN GAPs found / tripwires | Est. changed lines | Biggest risk |
|---|---|---|---|---|
| T718 | READY conditional on dependencies | L02/L03 proof repairs; conditional consumer conflict | 300–500 | atomic timer and job-scoped photo state |
| T719 | READY conditional on dependencies | L04/L05 proof repairs; consent ruling resolved | 250–450 | request-specific consent and held close replay |
| T736 | READY conditional on dependencies | L06 persistence clarification if no seam | 150–350 | persisted job association after card approval |
| T760 | READY conditional on dependencies | None established | 70–220 | trade-to-job association and duplicate coverage |
| T823 | READY conditional on dependencies | L07/L08 proof repairs; conditional page/service/twin seam | 350–600 | shared page parity and age-before-check-in |
| T878 | READY conditional on dependencies | Conditional pre-T801 fixture seam | 350–600 | page state precedence and timer stability |
| T548 | HOLD — partial pins only; ownership/press ruling needed | Manifest exception; press/payment fake contract and matrix budget | 450–600+ | closed matrix and sentinel instrumentation |
| T549 | HOLD until final phase-1 dependency base | Final dependency base not verifiable | 120–300 report | audit coverage within bounded context |

No Rust, PostgreSQL, browser, CI or coverage execution performed. Supplied run logs are historical only. No repository code changed. All task-specific tests are mapped to the supplied drafts, with additional proof requirements. Claim-base dependencies may move code and invalidate assumptions; workers must re-check named seams.