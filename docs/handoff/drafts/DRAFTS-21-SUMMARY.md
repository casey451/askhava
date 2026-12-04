# DRAFTS-21 — pre-claim handoff

| Task | Status | PLAN GAPs found | Est. implementation lines | Biggest risk |
|---|---|---:|---:|---|
| T120 | HOLD | 5 | 800–1,200+ without reuse/credit | Partial sentinel falsely certifies J1–J4 privacy; 600-line ceiling and helper ownership |
| T550 | HOLD | 3 | 120–300+ report | Audit may run before late safety/privacy/communications fixes |
| T125 | HOLD | 4 | 200–300+ new report, plus unchanged parts | Fresh audit becomes stale after cleanup; incomplete Ally/ASVS evidence |
| T126 | HOLD | 6 | 400–800+ | Final proof order, security duplicate cleanup, test-preserving deletion, file ceiling |

18 numbered gap entries across four drafts, including recurring issues (not 18 independent defects). Estimates are planning ranges, not measured diffs. HOLD means resolve the applicable plan decisions and verify claim-base conditions before spending a build attempt; not a claim that the product is broken.

Priority: establish the final-code dependency barrier for both audit parts; resolve sentinel full-journey/log coverage and ownership; decide final re-audit after cleanup and proof ordering. Preserve the existing ahead-written pins, do not weaken any passing test. T550/T125 are review maps, not performed audits. No repository edits made.

Verification: supplied ZIP only. Ran static Python checks: rust rules 0, code docs 0, crates 0, trace spec 0 errors, split architecture notes 0; strict duplicates 20 findings (24 groups, 4 kept). Computed dependency closures and missing prerequisite frontier from tasks.json. No live main/kit-state/CI access, Rust compilation, PostgreSQL/Playwright execution, Twin chaos or coverage measurement. Earlier TESTS-15 Rust pass is reported by its supplied run-results file, not reproduced here. Recheck paths and line anchors at actual claim base; dependency status cannot be inferred from snapshot alone.
