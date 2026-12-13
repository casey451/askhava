# Brains: the expertise behind the build

**Adopted:** October 29, 2026 (D-487; three brains added the same day, D-491). **Not locked:** brains are not in `kit/plan.lock` (the locked list is in `scripts/check_plan_lock.py`, D-7223), but a change still needs a decision entry. **Never above the spec** (each brain's header points here): a brain explains and sharpens; when a brain and `docs/spec/` or `docs/architecture.md` disagree, build the spec and report the disagreement in your task report (and in `docs/decisions.md` if your task owns that file).

Laftly is built and maintained entirely by AI sessions that start with no memory. Each brain is a careful specialist's sourced knowledge for one part of the work: the recognized authorities, their rules, why each exists, and how it maps to Laftly's numbered requirements. Every principle cites a URL to a primary or authoritative source; anything not sourced is marked `[inferred]`.

| Brain | Read it before | Serves |
|---|---|---|
| [rust-production.md](rust-production.md) | Any Rust code (R1 to R18) | SEC-029 to SEC-031, SEC-046, JOB-004, JOB-006, D-481 |
| [postgres-operations.md](postgres-operations.md) | Migrations, roles, the task queue, backups, the restore drill (P1 to P15) | D-092, OPS-012 to OPS-022, PRIV-002, JOB-006 |
| [sms-compliance.md](sms-compliance.md) | `messaging`, `intake`, the SMS terms, the campaign registration (S-tags) | CON-*, TXT-*, QH-*, TERMS-011 to TERMS-014, D-305, D-424 |
| [payments-stripe.md](payments-stripe.md) | `payments`, `picks` confirm and release, the business terms (P-tags) | FEE-*, PICK-048, PICK-056, SEC-039 |
| [accessibility-forms.md](accessibility-forms.md) | `site`, `portals`, every page and form, the Gate B script | A11Y-*, WEB-*, SEC-042 |
| [email-deliverability.md](email-deliverability.md) | `messaging` email, `adapters` email, inbound email, the DNS records | SEC-025, SEC-028, BIZ-040, PRIV-026, TXT-034 |
| [contractor-lead-experience.md](contractor-lead-experience.md) | `businesses`, the quote form, the loss notice, fee wording, the hand-run test | BIZ-*, FEE-031, PICK-026, OPS-039 |
| [operator.md](operator.md) | Any business decision or plan change | D-455 to D-467, `docs/PREBUILD.md` |
| [ai-intake.md](ai-intake.md) | The `ai` adapter and stand-in, the intake conversation, the scrubber, AI quote summaries and note screening (N-tags) | AI-*, INT-039 to INT-041, PRIV-014, PRIV-026, PICK-003, PICK-052, CARD-013 |
| [legal-terms-privacy.md](legal-terms-privacy.md) | Drafting or testing the terms, the privacy policy, the SMS terms, consent records, the incident plan (L-tags; not legal advice) | TERMS-*, PRIV-*, WORD-*, CON-005, CON-007, CON-021, OPS-020 |
| [deploy-operations.md](deploy-operations.md) | The Dockerfile, the Railway projects, DNS and Cloudflare, backups and the restore drill, alerts, the health page, Gate C (O-tags) | OPS-*, SEC-001 to SEC-012, SEC-021, SEC-028, SEC-040, SEC-045, SEC-049 |

## How a session uses a brain

1. Your task prompt lists the brains for your module under "Files you read". Read the sections for your task, not the whole file.
2. When a design choice rests on a principle, cite its tag (for example `R7`, `S12`, `P4`) in the pull request text and, for a rule the code applies, in the `///` comment beside the requirement ID (`docs/code-docs.md`).
3. Run the brain's review checklist before hand-in. The fresh-eyes reviewer runs it too.
4. A gap or conflict a brain names is a **proposal**, not a rule: a task may not add it. Adopted proposals carry a decision number, the rest wait for a plan change (first edition D-490; second edition's corrections the build depends on D-492: 22 new requirements, 29 rewrites); the three new brains' other proposals wait for the re-plan after the hand-run test, each listed in D-492 with its reason.
5. A brain is corrected by a plan change with a decision entry. Add the date to "Last verified" when you re-check its sources.

## What is not here

- **Trade knowledge** (what each home-service trade needs to know to quote): `docs/catalog/trade_kb/`.
- **Copywriting**: `docs/copy/copy-panel.md`, `docs/voice.md`.
- **Arizona licensing law**: `docs/catalog/trade_kb/foundation/az_license_master.md`, `docs/catalog/license_map.yaml`.
- **Security threat model**: `docs/threat-model.md` (ASVS 5.0 L2).
- **The earlier research packs** (legal memos, the simulations, the GTM pack, the first operator pack) lived under `/home/claude/hhq/outputs/` outside this repository and are not reachable from a new session. `docs/risk-register.md` R-19 tracks bringing them in. `operator.md` is a rebuilt, sourced condensation of the operator pack.
