# Risk register: rows closed in the doc trim

Rows moved verbatim from `docs/risk-register.md` (D-7372), with the compliance lines as they cited it before they were re-cited by risk ID. Their closed rows, with evidence, are in the register's Closed table.

## Closed rows as they stood

| ID | Risk | Sev | Owner | Mitigation in the plan | Resolution criterion | Status |
|---|---|---|---|---|---|---|
| R-02 | **`Twin` was a required check that could never become real.** `twin/` did not exist on `main`; the workflow ran a smoke copy of the old simulator that exits 0; nothing created the gate | High | automatic (T172, T074) | New harness task T172 (stage 1) brings the twin into `twin/` with `gate.py`, waivers and self-tests and switches `twin.yml`; T074 links it to the app's rules | T172 merged with a deliberately broken waiver shown turning `Twin` red; T074 merged with a planted fee bug shown turning it red | accepted 2026-10-29 (D-495), closed by T172 and T074 |
| R-03 | **Coverage floors landed late; the journeys never ran in a required check; mutation tooling had no owner** | High | automatic | T169 split (coverage first, before T022 and T034; T173 carries Ally and the e2e job); T169 creates `tests/coverage_floor.json`; T056 owns `run_named_mutants.py` | T169, T173 and T056 reports each show their negative test turning a check red | closing |
| R-05 | **Model allocation disagrees across documents.** `kit/tasks.json` puts 127 of 171 tasks on Opus; `BUILD_BRIEF.md:497` says Sonnet does most code; `Build_Plan.md` plans about 10% Opus; D-115 chose per-task | Medium | Casey (decision) / Claude | D-115 and `validate_tasks.py` force Opus review on money, privacy, security, recovery; the brief's step-up rule covers Sonnet failures | Decided (D-483): Sonnet by default, Opus for sensitive application code with Opus review; `validate_tasks.py` enforces it; 113 Opus, 50 Sonnet | closed 2026-10-28 (D-483) |
| R-07 | **Rules enforced only by a reader, and checks that ran from the branch they tested** | High | Claude (this audit) | `Governance` check from `main`'s rules; plan lock; change rules; skip guard; Rust source rules; crate allow-list; ordered append-only decisions | `Ci` and `Governance` green on this PR; the ruleset taps in E-2 done | closed 2026-10-29 (E-2 done, D-494) |
| R-08 | **Progress was counted in tasks.** A task DONE says nothing about whether a requirement is verified | Medium | Claude (this audit) / runner | `scripts/progress.py` computes verified requirements; the runner pastes it into STATUS.md | STATUS.md on `claude/kit-state` shows the requirements block after the first post-Gate-P cycle | closed 2026-12-16 (D-7354): `STATUS.md` on `claude/kit-state` shows the "Progress (requirements verified)" block |
| R-09 | **The hand-run test and Gate P come before any code.** Nothing technical is wrong with that, but a "change the plan first" result (PREBUILD item 13) will re-open requirements after the task graph and prompts were generated from them | Medium | Claude (re-plan pass, PREBUILD item 14) | The re-plan pass is a plan-change PR with the lock and decisions; prompts regenerate from the task file | The re-plan PR merged green with `validate_tasks`, `trace_spec`, `gen_prompts --check` and the lock all passing | closed 2026-10-29 (D-495: the test is no longer a gate) |
| R-23 | **The homeowner journey is not wired end to end.** The quote page's final Pick stores nothing and sends no code, and an Open job never reaches Quotes ready on its first quote, so neither a page pick nor a "2 YES" text pick works end to end, and the first-quote text never goes; and no production code asks the ZIP or sends the job cards at all (D-1516, D-1517, D-1521) | High | automatic (T247, T246, T411, T251) | T247 builds the first-quote move and its text; T246 builds the page pick (one pick rule, the Verify code, the stored pick and its terms acceptance); T411 stores the scrubbed description and the shown card the sender reads (D-3189); T251 builds the ZIP question and the card sender | T246, T411 and T251 merged with TD-PICK-45 to TD-PICK-47, TD-JOB-11, TD-PRIV-27, TD-INT-38 and TD-CARD-14 green | Open until T246, T411 and T251 merge |

## Compliance lines before the re-cite

From `docs/compliance/README.md`:

**What this is not.** It is not a certification claim, not an independent audit, not a penetration test and not proof that any live control works. An AI review (a fresh Opus session, T125, T140) is engineering review, not an independent ISMS audit (`audit-and-review.md`). The build's own risk register still says certification is a post-launch decision (`docs/risk-register.md:26`, R-21); this folder only prepares for it without adding build gates.

From `docs/compliance/audit-and-review.md`:

A fresh Opus session reviewing code (each task's reviewer, T125, T140) is engineering review. It is valuable and stays in the plan, but it is **not** an independent internal audit of the ISMS: the reviewer runs on the same account and runner as the builder (R-13, `docs/risk-register.md:23`), it cannot interview people or inspect consoles, and it cannot accept risk. An AI session may prepare an audit pack (evidence pointers, sample lists) but the auditor is a person who did not do the work.

From `docs/compliance/reconciliation.md`:

| ISMS-05 Roles, separation of duties | OWNER_ACTION_OR_EXTERNAL | One person holds every role (`docs/legal/information-security-program.md:10`; OPS-002, `docs/spec/ops-recovery.md:6`; R-11, `docs/risk-register.md:20`) | Roles table in `README.md` | Casey approves the roles and decides on a deputy (`owner-actions.md` P0) |

From `docs/compliance/reconciliation.md`:

| TECH-01 Agent identity vs owner approval | OWNER_ACTION_OR_EXTERNAL | `.github/CODEOWNERS:1`–`20`; R-14 accepted (`docs/risk-register.md:21`); R-37 open: the backup runner's Claude job keeps broad write rights and the push token (`docs/risk-register.md:41`; `docs/for-casey-review.md:27`) | T345 pins actions (QUEUED); no task trims permissions | Casey maps privileges by actor on GitHub, host, Stripe, Twilio. Secondary: **N-01** (proposed) trims the job and runs the negative approval-bypass drill |

From `docs/compliance/reconciliation.md`:

| TECH-02 Privileged MFA, recovery, recertification | OWNER_ACTION_OR_EXTERNAL | App side DONE: T086 owner password plus passkey or TOTP, recovery codes (`tests/security/tests/owner_auth.rs`); R-11 criterion (`docs/risk-register.md:20`) | T303 serves owner sign-in (QUEUED) | Casey records vendor-console MFA and recovery (opaque labels only) and a yearly access review |

From `docs/compliance/reconciliation.md`:

| F-02 Agent review is not independent approval | OWNER_ACTION_OR_EXTERNAL | R-14, R-13 (`docs/risk-register.md:21`, `:23`), R-37; N-01 proposed |
