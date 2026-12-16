# Twin warnings: K5 evidence and the K8 plan as first written

Moved verbatim from `docs/twin-warnings.md` on December 16, 2026, when that file was shortened to findings, dispositions and decisions. History: kept as written in kit step K5 (October 2026) and not kept current. Line citations here are as K5 wrote them.

## From section 1 (lines 9 to 26 as of that day)

## 1. How this was investigated

- The twin was copied to a scratch directory outside the repository and run there, because `twin.py` writes `results/` next to itself (`sources/01_spec/hhq_twin/twin.py:1178`) and `sources/` is read-only. Nothing in `sources/` changed.
- Data: only the twin's own simulated people and businesses (`sources/01_spec/hhq_twin/README.md:5`). No real person's details were used or produced.
- Interpreter: Python 3.11.17 in the build VM (the twin is standard library only; CI uses 3.12).
- **Determinism.** `python3 twin.py all 5` run twice, with `PYTHONHASHSEED=0` and `PYTHONHASHSEED=12345`, printed identical output, and that output matched the committed `sources/01_spec/hhq_twin/results/console.txt` exactly (no diff). The twin seeds its own random generator per run (`sources/01_spec/hhq_twin/twin.py:48`), so a scenario and seed always reproduce the same instances. The full run takes about 73 seconds.
- **Stress-test numbers reproduced.** F03's figures come from small seed counts: `python3 twin.py normal_fixed 1` prints 6.0 `qualified_business_left_out` (the "6 business left out" warnings, `sources/02_build_plan/Kit_Plan_Before_Coding.md:34`), and `python3 twin.py vendor_chaos_fixed 2` prints 4.5 left out and 3.5 outside-license per run. With the committed 5 seeds the rates are 5.4 and 2.8 (`normal_fixed`) and 5.2 and 2.4 (`vendor_chaos_fixed`). Both commands exit 0.
- **Cause analysis.** A scratch script re-ran each scenario with `twin.build` and `twin.check` (`sources/01_spec/hhq_twin/twin.py:1073`, `sources/01_spec/hhq_twin/twin.py:688`), then, for every warning, read the request's two AI readings from the off-database intake log, the plain-keyword matches, the intake questions sent and the homeowner's replies, and the job types the app finally stored. Every warning in `normal_fixed` and `vendor_chaos_fixed` (seeds 1–5) fell into one of the causes in section 3; none was left unexplained.

**Reproduce one warning** (from the repository root; scratch copy so `sources/` stays untouched):

```
cp -r sources/01_spec/hhq_twin "$TMPDIR/hhq_twin" && cd "$TMPDIR/hhq_twin"
python3 twin.py normal_fixed 1        # prints 6.0 x qualified_business_left_out, exits 0
python3 -c "import twin,json; c=twin.deep_update(json.load(open('twin_config.json')), json.load(open('twin_scenarios.json'))['normal_fixed']['overrides']); s=twin.build(c,1); s.run(c['days']); r=s.app.requests['1247']; print(r['original_text'], r['trade'], r['job_types'])"
                                      # AC blowing warm air 86405 hvac ['hvac_other']
```


## From sections 4 and 5 (lines 60 to 89 as of that day)

## 4. Every matching warning in the v9.3 scenarios, by cause

Counts are instances over seeds 1–5 (divide by 5 for the per-run rate the twin prints).

| Cause | What happens | `normal_fixed` left out / outside | `vendor_chaos_fixed` left out / outside | Disposition |
|---|---|---|---|---|
| **C1** | A trade answer drops the plain-keyword job type; the job is stored as `<trade>_other` (section 3) | 18 / 0 | 11 / 0 | **Resolve** (D-102) |
| **C2a** | The homeowner picked the wrong numbered trade (the simulated person answers wrongly about 5% of the time, `sources/01_spec/hhq_twin/twin.py:258`) | 8 / 11 | 0 / 0 | **Document** (D-106): the homeowner's own answer decides; narrowed further by D-105 |
| **C2b** | The re-ask "Sorry, which one? Reply 1 or 2." (`sources/01_spec/hhq_twin/app.py:511`) does not repeat the options, so the reply is a guess | 1 / 2 | 1 / 3 | **Resolve** (D-103) |
| **C2c** | A word answer is misread: "just a small repair" matches heating/AC because "rep**air**" contains "air" (`sources/01_spec/hhq_twin/app.py:67`, `sources/01_spec/hhq_twin/app.py:507`), and "small repair" never matches the handyman option the question itself offered | 0 / 0 | 3 / 3 | **Resolve** (D-103) |
| **C2d** | The two AI readings named two different wrong trades; the question offered only those two, so the keyword trade (the right one) was never offered (`sources/01_spec/hhq_twin/app.py:591`) | 0 / 0 | 3 / 2 | **Resolve** (D-104) |
| **C2e** | Both readings agreed on a wrong trade and no question was asked, because the keyword trade check matched several trades including the AI's ("Water heater not getting hot" matches plumbing "water" and heating/AC "heat") | 0 / 0 | 4 / 4 | **Resolve** (D-105) |
| **C3** | The homeowner picked the wrong job type in "Which fits best?" (about 10% wrong, `sources/01_spec/hhq_twin/twin.py:250`) | 0 / 1 | 4 / 0 | **Document** (D-106) |
| **Total** | | 27 / 14 | 26 / 12 | |

Scratch-copy observation, not a committed test (the stage 1 twin task proves it through the gate): after C1, C2b and C2c were fixed in the scratch copy, the remaining instances were only C2a, C2d and C2e, as expected (the run's random path shifts with any rule change, so the counts move: `normal_fixed` 2.4 left out and 1.8 outside per run, `vendor_chaos_fixed` 1.4 and 2.6). C2d and C2e were not patched in the scratch copy, because the fix needs the simulated homeowner to read three options and a catalog-based keyword list; they are left for the stage 1 twin task, which proves them with the gate.

**Why C2a and C3 are documented, not resolved.** The homeowner is asked because "they know their job" (`sources/01_spec/hhq_twin/app.py:601`; INT-013, INT-014); the app cannot know better than an explicit wrong answer, and the oracle knows the truth only because it wrote the person. Two limits keep this from becoming a loophole:

- after D-105, a wrong trade answer can't send a job whose words name a licensed job type to a license that doesn't cover it: the keyword job type stays a candidate, the candidates then span licenses, and "Which fits best?" is asked (INT-014). Only a second wrong answer gets through;
- the waiver needs evidence per instance (section 6.4): the simulated homeowner must have recorded that it answered wrongly, and the stored job type must be the one it chose. A warning with no such record is not waived.

**Vendor faults play no part.** The chaos scenario adds failed and late texts, duplicate and late webhooks, a Stripe outage, an AI outage and ROC CAPTCHAs (`sources/01_spec/hhq_twin/README.md:36`); every matching warning in it traced to intake classification, and its rates (5.2 and 2.4) are close to `normal_fixed`'s (5.4 and 2.8). The extra causes C2c to C2e show up there only because its random path produced those wordings.

## 5. The v9.1 scenarios (`vendor_chaos` and the other names without `_fixed`)

`vendor_chaos` reports 233.0 outside-license and 115.4 left-out per run (`sources/01_spec/hhq_twin/results/console.txt:91`–`sources/01_spec/hhq_twin/results/console.txt:92`). Those scenarios run the design as it was before v9.3: no job-type matching and a cap on cards per request (`sources/01_spec/hhq_twin/app.py:806`–`sources/01_spec/hhq_twin/app.py:807`), both superseded (CARD-001, CARD-003; `sources/01_spec/Changes_Since_v9.3_AUTHORITATIVE.md:13`). They also use the old brand, old fees and old texts (`docs/sources.md:34`).

**Disposition: reject as a gate input (D-107).** Their failures are the expected result of a superseded design. They are kept as **negative controls**: the gate runs `normal` seed 1 and fails if it does **not** report `job_card_outside_license` and `qualified_business_left_out`, which proves the checks still fire.


## From section 6.3 (lines 109 to 129 as of that day)

### 6.3 Harness change for K8 (protected paths: K8 is a `harness` task, `BUILD_BRIEF.md:70`)

1. **`twin/`:** copy `sources/01_spec/hhq_twin/` verbatim to `twin/` (the layout's twin folder, `BUILD_BRIEF.md:92`), so the gate and stage 1 edit the copy and `sources/` stays fingerprinted.
2. **Structured instances.** In `twin/twin.py`, give `check()`'s `bad()` a third argument with the instance's IDs (request, business, card, pick, call session) and return it with each instance; the printed report stays as it is.
3. **Actor evidence.** In `twin/twin.py`, where the simulated homeowner answers the trade question and "Which fits best?" (`sources/01_spec/hhq_twin/twin.py:250`, `sources/01_spec/hhq_twin/twin.py:258`), record on its job (`_sim_truth`) whether the option it sent differs from the option matching its own job, and which option it sent.
4. **Independent license oracle.** The gate checks `job_card_outside_license` and `qualified_business_left_out` against `twin/oracle/license_scope.json`, never a table imported from `twin/app.py` or `app/`. For the old twin it is written by hand from v9.3's license table (`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:133`–`sources/01_spec/Havasu_Home_Quotes_Technical_Blueprint_v9.3.md:142`), not copied from `CLASS_ALLOWS`; in stage 1 it is generated from `docs/catalog/categories.yaml`. The simulated businesses' ticked job types also come from this file. A gate self-test (6.5) checks it against every row of `docs/catalog/matching_examples.yaml` (D-110) that its job types can express.
5. **`twin/gate.py`** (standard library only):
   - refuses to run (exit 2) unless `PYTHONHASHSEED` is `0`, which the workflow sets;
   - runs every gate scenario and seed in-process through `build`, `run` and `check`;
   - holds a frozen list of the required check keys (the 56 today, plus any stage 1 adds through a harness change) and exits 2 if the twin no longer declares one of them, so removing or renaming a check can't make the gate pass;
   - applies `twin/waivers.json` (6.4) to every instance;
   - runs the negative control (section 5) and the self-tests (6.5);
   - prints a table per scenario (instances, waived by which entry, unwaived) and every unwaived instance with its IDs, then writes `twin-report.json` (uploaded as a workflow artifact);
   - exit 0: no unwaived instance, controls fired, waiver file valid; exit 1: any unwaived instance, a class ceiling exceeded, or a negative control that did not fire; exit 2: `PYTHONHASHSEED` not `0`, a required check missing, or a waiver-file error (unknown check key, unknown evidence predicate, decision ID missing from `docs/decisions.md`, stale pinned entry, malformed entry);
   - `--no-pinned` ignores pinned entries (used by the stage 1 done check); `--seeds N` widens the seed range.
6. **`twin/waivers.json`:** written by K8 from one gate run with the twin as-is: one pinned entry per current instance, each with its cause code from sections 3, 4 and 7 and decision ID; the class entry for `homeowner_answered_wrong` (D-106) with ceilings set from the measured counts. An Opus reviewer checks that every pinned entry has a cause listed in this file.
7. **`.github/workflows/twin.yml`:** replace the smoke run (`python3 twin.py normal_fixed 1` on a copy) with `PYTHONHASHSEED=0 python3 twin/gate.py`; drop the "INFORMATIONAL" comment; keep the job name `Twin` and `permissions: contents: read`. `nightly-main.yml` already calls it. Once the pinned list is empty, the nightly run adds `--seeds 20`.
8. **Path protection:** add the whole of `twin/` to the runner's protected paths: the checks (`check()` and `bad()` in `twin/twin.py`), the simulated people's wrong-answer evidence, `twin/gate.py`, `twin/waivers.json` and `twin/oracle/license_scope.json`. Only a `harness` task with an Opus review may change any of it (rule 7, `BUILD_BRIEF.md:70`; rule 6, `BUILD_BRIEF.md:69`), so K6 types the stage 1 twin task as `harness`.
9. **PII scanner:** the twin's generated phone numbers (for example `+1928700` followed by four digits) look real. The scanner allowlists the twin's generator patterns explicitly, never the whole `twin/` path, and new fixtures use the fictional `555-01xx` range (D-109).
10. **Running and summarizing:** the gate is run in sessions by the Haiku twin-runner subagent, which returns only the summary table and unwaived instances (`sources/02_build_plan/Build_Plan.md:189`).


## From section 8 (lines 190 to 197 as of that day)

## 8. What the stage 1 twin task inherits

- Fix C1 (D-102), C2b and C2c (D-103), C2d (D-104) and C2e (D-105) in the twin's rules, and the same rules in the app's intake through its tests (`docs/test-design.md`, TD-INT-03 to TD-INT-06).
- Triage every R-TRIAGE item in section 7 to resolve or document (done by T006, D-525; T007 turns the documented pins into evidence-based class waivers or removes them).
- Run as a `harness` task with an Opus review, since all of `twin/` is protected.
- Re-measure the D-106 class-waiver ceilings after the fixes.
- Pass `gate.py --no-pinned`: no pinned waiver left, only the D-106 class waiver.
- Keep the negative control and the gate self-tests green.
