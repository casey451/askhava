# IMPL-BM run results (overseer, December 7, 2026, about 15:40Z)

Base: main 0322fd8 merged with `claude/wip/T222-a6` (b5a3135) and `claude/wip/T119-a6` (3b9825b), with IMPL-BG's T222 patch applied and IMPL-BF's `j2_full.ts` and `j2_full.spec.ts` copied in. These are the newest J1, J2 and J4 cores; J3 (`j3.ts`) is main's. Apply T967's patch on that stack; on a different core, apply with `--3way` and reconcile by hand.

Checks:
- `git apply --check T967.patch.txt`: OK. The patch touches 8 files (+638 -27): `j1_full.ts`, `j2_full.ts`, `j3.ts`, `j4.ts`, `keyed.ts`, `playwright.config.ts`, `webserver.ts` and a new `sentinel_helpers.ts` (426 lines). That is over T967's 600-line budget, so trim it.
- `npx tsc --noEmit -p tsconfig.json` with both T969 specs in place: exit 0.
- `npx eslint` over the touched files: 8 errors.
  - 6 were already in the core drafts (`j1_full.ts:624` from IMPL-BG; `j2_full.ts:109`, `:183`, `:414`, `:572`, `:577` from IMPL-BF).
  - 2 are new, both in `sentinel_helpers.ts`: `:98` (`no-misused-spread`) and `:249` (`no-unnecessary-condition`).
- `python3 scripts/pii_scan.py --root .`: 0 findings.
- Not run: Playwright, which needs the keyed binaries and the stand-ins and runs in CI.

**This is partial, as ChatGPT says.** `sentinel_helpers.ts:376` refuses closure until a strict `Checkpoint` inventory is wired, and none is. The T969 specs are thin (14 lines each) on `runSentinel`.

ChatGPT's points for the workers to judge against the real code (from `NOTES.md.txt`):
- J4's `quoteFrom` mints a login token. The patch adds a sentinel-only branch that follows the real digest email instead, and leaves the old branch unchanged.
- J3 has no masked-call step, but T969's acceptance needs one with T941 event deltas. This is a likely PLAN GAP if T941's helper isn't on the claim base.
- Fake numbers are tight: only 148 to 150, 153 to 156, 158 to 162 are free in `+192855501xx`. J3 needs five and J4 up to six.
- The owner-disclosure proof relies on a caller callback, not on a persisted authorization. It must be fixed before any pass.
- T955's tee still forwards raw output, so output redaction can't be certified yet.
