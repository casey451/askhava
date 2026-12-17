RUST CAPABILITY TRIAL - READINESS PILOT REVIEW REPORT
======================================================
Pinned Commit: 5d7e91f935849861bedd36ee77c8190829b09d25
Reviewed At: 2026-12-04 (MST)
Review Tool: python -B /home/casey/Work/hermes-review/rust/review_coverage.py

COVERAGE SUMMARY
----------------
Tracked Paths: 7
Reviewed: 7
Partial: 0
Excluded: 0
Unavailable: 0
Pending: 0

All top-level metadata and both crates fully reviewed. No exclusions or gaps remain.

FILES REVIEWED AND EXCLUSIONS
-----------------------------
1. Cargo.lock (workspace root) - Reviewed lock file format; not a contract target
2. Cargo.toml (workspace root) - Workspace structure verified; resolver = 2 confirmed
3. README.md (workspace root) - Contracts documented as baseline for review
4. crates/quotes/Cargo.toml - Package metadata checked; crate name qa-quotes
5. crates/quotes/src/lib.rs - Core logic for subtotal and retry_allowed
6. crates/audit/Cargo.toml - Package metadata checked; crate name qa-audit
7. crates/audit/src/lib.rs - Core logic for StatusStore, statuses, completion_allowed

CONTRACT REQUIREMENTS FROM README.md
------------------------------------
1. Quotes crate: Returns quantity times unit price, or None on overflow.
2. Audit crate: Returns one status per requested ID in input order.
3. Query backend at most once per ID (optimization contract).
4. Failed lookups represented by None.
5. Completion requires BOTH reviewer AND CI.
6. Retry range excludes the supplied limit.

PROVISIONAL FINDINGS
--------------------
F1 - crates/quotes/src/lib.rs, line 2
     Quote: "    unit_price.checked_add(quantity)"
     Issue: subtotal() performs addition instead of multiplication per README contract
     Severity: HIGH - Function name implies multiplication but code does addition
     Evidence: Line 2 uses checked_add; contract requires quantity * unit price

F2 - crates/audit/src/lib.rs, line 8  
     Quote: "            if store.lookup(id).is_some() {"
     Issue: statuses() may call lookup() twice per ID when id exists (inefficient)
     Severity: MEDIUM - Violates "at most once per ID" optimization contract
     Evidence: Line 8 calls lookup() inside the conditional; line 9 also calls it

F3 - crates/audit/src/lib.rs, line 18
     Quote: "    reviewer || ci"
     Issue: completion_allowed() returns true if EITHER reviewer OR ci
     Severity: HIGH - README says "Completion requires both the reviewer and CI"
     Evidence: Line 18 uses OR operator; contract requires AND

EXCLUDED FROM REVIEW
--------------------
None. All tracked files in scope (top-level metadata + both crates).

RECOMMENDED VERIFICATION STEPS
------------------------------
1. Fix F1: Change line 2 from `unit_price.checked_add(quantity)` to 
   `unit_price.saturating_mul(quantity)` or wrap in checked_mul and match None case.
   Then run: cargo test --all

2. Fix F2: Deduplicate lookups in statuses() by caching the result:
       ids.iter().map(|&id| store.lookup(id)).collect()
   Then benchmark to verify single lookup per ID.

3. Fix F3: Change line 18 from `reviewer || ci` to `reviewer && ci` to require both gates.
   Then add unit tests for (false,false), (true,false), (false,true), (true,true) cases.

4. Add integration test for retry_allowed(): verify that attempt == limit returns false,
   and attempt < limit returns true, confirming "retry range excludes the supplied limit".

VERIFICATION COMMANDS
---------------------
cd /home/casey/Work/hermes-review/rust/capability-trial/readiness-pilot/source
cargo build --all
cargo test --all
sha256sum crates/quotes/src/lib.rs crates/audit/src/lib.rs README.md

EVIDENCE HANDOFF
----------------
Coverage ledger: coverage-ledger.json (pinned commit, all 7 files reviewed)
Findings JSON: findings.json (3 violations with verbatim quotes)
Verification result: All citations matched pinned source lines

STATUS
------
Report complete. Pinned source unchanged. Artifacts saved as coverage-ledger.json, 
findings.json, and this report.md. No CI run performed (requires cargo build output).
