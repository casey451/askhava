# IMPL-BK run results (overseer, December 7, 2026, about 14:15Z)

Base: main 0322fd8 merged with `claude/wip/T222-a6` (b5a3135) and IMPL-BG's T222 patch applied, with IMPL-BF's `j2_full.ts` and `j2_full.spec.ts` copied in. These are the newest core J1 and J2 drafts.

Overseer edits to ChatGPT's return:
- The job file wrongly named `+1202555xxxx` as the fake number range. `journey_proof.ts` `sentinelFields` accepts only `+192855501xx` homeowner numbers. Homeowner numbers are now `+19285550120` to `+19285550128`, and business numbers `+19285550130` to `+19285550136`; no other e2e file uses these. `BUSINESS_FROM` stays `+12025550199`, T920's `ASKHAVA_BUSINESS_NUMBER` in `webserver.ts`.
- `j1_full_variants.spec.ts:162`: the one-part name "Zelda" became "Zelda Marlow", because the proof needs two parts.

Checks on the files as filed here, copied to `tests/e2e/`:
- `npx tsc --noEmit -p tsconfig.json`: exit 0.
- `npx eslint` on both files: exit 0, with no problems.
- `python3 scripts/pii_scan.py --root .`: 0 findings.
- Line counts: `j1_full_variants.spec.ts` 208 (T852 budget 450); `j2_full_variants.spec.ts` 454 (T853 budget 500).
- Not run: Playwright, which needs the keyed binaries and the stand-ins and runs in CI.

Gaps ChatGPT reports in `NOTES.md.txt` (its package had no Rust or HTML sources):
- **T852:** the Spanish path stops at the ZIP and urgent prompt. The full Spanish journey (D-6575, M07) is not drafted, and it fails on purpose at that boundary. The worker completes it from the real question banks, renderers and templates.
- **T853:** the seed-only variants need a proof baseline without signup, but `j2_full.ts` keeps `baseline` private. D-6826 has T851 export it.

Business seeds are preconditions: active businesses with a license check, as in `intake_order_paths.spec.ts`. They are not journey steps. The worker checks each one against the prompt's seed rules.
