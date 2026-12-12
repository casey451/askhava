# Twin chaos run, Phase 1 (stage 5)

Recorded by T126 (stage-5 cleanup; former T124, P-1; D-485, D-491, D-6334). This is the stage-5 exit clause "twin chaos run zero new problems against the committed baseline" (`docs/build-readiness.md:42`).

## What ran

- Commit: main `ede375d706115fd06fbade796502d6a269747961` (T125's merge, the audited tree), on branch `claude/task/T126-cleanup-stage5` before any T126 commit.
- `SQLX_OFFLINE=true cargo build -p askhava-server --bin rules_bridge --locked`: exit 0.
- `PYTHONHASHSEED=0 python3 -m twin chaos --baseline twin/chaos_baseline.json`: exit 0. The run uses `target/debug/rules_bridge`, so the twin checks the app's own rules (`twin/__main__.py`, `chaos`).

## Result

```
twin chaos: 99 problems, 0 not in the baseline
```

- Baseline: `twin/chaos_baseline.json` (committed by T074, last changed in `e292a7f604`): 3 scenarios, 5 seeds, 99 known problems.
- This run: 99 problems, all in the baseline, so **zero new problems**. No `NEW` line was printed.

## Same tree as the nightly

`git diff --stat 9b81b47 ede375d -- app migrations tests twin` prints nothing: the app, migrations, tests and twin are byte-identical to `9b81b47` (T972's merge), where nightly-main run 48919434987 was green on every job (`ci`, `twin`, `a11y`, `named_mutants`, `stripe_ips`). The commits after it (T549, T550, T125 and plan fixes) change only documents and the plan.
