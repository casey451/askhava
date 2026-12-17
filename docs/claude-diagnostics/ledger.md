# Issue status ledger

One row per GitHub issue that has been triaged, sorted by issue number. `issues-index.md` lists every issue. An issue it lists that has no row here has not been triaged yet. To find those, list the issue numbers in both files and compare:

```
grep -o '^| \[#[0-9]*\]' docs/claude-diagnostics/issues-index.md | tr -dc '0-9\n' | sort -u > /tmp/index.txt
grep -o '^| #[0-9]*' docs/claude-diagnostics/ledger.md | tr -dc '0-9\n' | sort -u > /tmp/ledger.txt
comm -23 /tmp/index.txt /tmp/ledger.txt
```

The last command prints each issue that is still untriaged. Issues filed after the index snapshot get a row here too, starting as `open`.

## Status values

- `open`: filed and not yet checked against current `main`.
- `confirmed`: reproduced on current `main`; a fix is not merged yet.
- `held`: a fix PR is ready but waits for a build pause before merging.
- `fixed`: the fix is merged, and the row names its evidence: the check or test that failed before the fix and passes after it, the PR, the merge commit and a passing CI run. A row is `fixed` only when all four are recorded.
- `stale`: the problem the issue reports no longer exists on current `main`. The row says what shows that.
- `duplicate of #N`, `not reproducible`, `not a defect`: the row says why.

`Re-checked` is the date the row was last verified against `main`. Every `fixed` row is re-checked before Hermes runs again.

## Ledger

| Issue | Title | Status | Evidence (check or test) | PR | Merge commit | CI run | Re-checked |
|---|---|---|---|---|---|---|---|
| #2158 | Advisory GHSA-rfgr-cjwv-66j6 on semver 7.0.0 - 7.8.5 | fixed (pending merge) | `python3 scripts/npm_audit.py` on `main` aa49953 printed `semver: GHSA-rfgr-cjwv-66j6 ... FAILED` (exit 1). With `package-lock.json` moving semver from 7.8.5 to 7.8.6 (`npm audit` gives `>=7.0.0 <7.8.6` as affected), it prints `npm audit: ok` (exit 0). `Ci` runs this check whenever `package.json` or `package-lock.json` changes ("TypeScript checks and npm audit"), and `advisory-watch` runs it nightly, so a return of the advisory turns `Ci` red. | this branch | | | 2026-12-17 |
