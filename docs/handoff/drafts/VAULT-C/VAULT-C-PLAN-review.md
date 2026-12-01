# VAULT-C-PLAN — Complete review package

All five files from the review ZIP are reproduced below in archive order. JSON and validator output are preserved in fenced code blocks.

---

# Source file: `NOTES.md`

# VAULT-C-PLAN — decision and pre-claim review

**Disposition: HOLD Gate C; do not claim these two records as written.** The two requested task slots are a bounded candidate split, not a claim-ready plan. The archive establishes a wider required-write closure than 20 files, and a dependency/authorization boundary that needs a ruling. No source code changed. Three static passes: (1) source-to-release provenance; (2) capability, retention and cryptography; (3) downstream consumers, tests and task-validator feasibility. No Rust or PostgreSQL integration test executed. Source paths below are relative to `repo/` in the supplied archive.

## 1. Options

| Option | Evaluation |
|---|---|
| A. Seal current contact at release | Reject as sole fix. A delayed paid/free release or emergency re-clear can copy B's address or B's pending email into A even if the result never changes again. `app/intake/src/conversation.rs:540–570`, `app/portals/src/pick_flow.rs:1549–1572`, `app/picks/src/release.rs:433–474`. Purge/repopulation makes provenance unrecoverable. |
| B. Capture job-scoped name/address from intake and pick-scoped email from choice; freeze release binding | Choose. The exact source is captured at the time the homeowner provides it. A release references an immutable version of those values, not the global contact. Support pre-job intake using a request-scoped encrypted capture with an explicit mapping to the eventual job; `migrations/0213_intake_request_job.sql:7–20` permits multiple jobs per request. Never select the latest answer by phone/contact. Preserve the global contact only for independently authorized non-release functions, not as fallback. |

A request-level staging record alone is not a job snapshot. If a request creates multiple jobs, the exact mapping of an address answer to jobs must be determined from the existing intake flow and confirmed by product owner where ambiguous. Each job must get an immutable authorized version; a later answer for another job must not overwrite it. Bind per-pick email on the same transaction as `record_contact_choice`, including the existing kept-pick rule. No email for call/text picks. Initial release and re-view and CALL-005 use the same frozen job version, with pick/business/contact/generation binding. D-3459 (`docs/decisions.md:1974`) is expressly superseded at Gate C by D-6194 (`:3140`).

## 2. Hard blockers / required-write closure

| ID | Severity | Evidence and required decision |
|---|---|---|
| P1 | Blocker | Architecture forbids cross-schema SQL/FKs and upward crate dependencies (`docs/architecture.md:190,234`). `privacy` cannot simply JOIN `picks.release`, `businesses.team_member`, `calls.number_pool`, `intake.request_job`, or `payments` from its own query. Recommend a narrow composition-issued, opaque authorization built from authoritative module APIs under the same transaction, plus privacy-local immutable binding registry; no generic caller-asserted UUID capability. Needs design/ownership approval, including how payment/pick/job/seat/line state is locked while audit commits before plaintext escapes. If that cannot be built within current layers, explicitly approve a narrowly scoped ID-only authorization mechanism and its architecture tests; do not sneak in cross-schema SQL. |
| P2 | Blocker | Even the minimal two tasks need more than 20 files. Candidate tasks allocate 10 each, but the additional required writes below are real. Approve additional ordered tasks (recommended: storage/intake, release/authority, read-back/email, tests/docs and cutover as needed) or explicitly revise budget. D-6190 requires all writes and changed contracts to be enumerated, not hidden (`docs/decisions.md:3137`). No partial shipping. |
| P3 | Blocker | Existing tests explicitly assert mutable contact reads, including a fabricated pick in `app/privacy/src/api.rs:540–580` and TD-PICK-52's direct global-email inspection (`tests/integration/tests/pick_contact_choice.rs:223–352`; `docs/test-design.md:454,497`). They must be changed under a logged decision, preserving all positive/negative authorization, audit, rollback and no-plaintext assertions. D-1894 limits real release-proof minting to approved paths (`docs/decisions.md:1336–1337`). |
| P4 | Blocker | Legacy ciphertext is AAD-bound to table/column/row/version (`migrations/0036_privacy_vault.sql:2–7`, `app/privacy/src/vault.rs:135–181`); copying it fails, and decrypting current values cannot establish historical provenance. No blanket backfill. Quarantine historical releases/pending picks until legitimate reauthorization; no charge or notice if missing data, with a product-approved remediation/refund workflow. Gate C remains closed until legacy resolution and proof of zero unverified releasable records. |
| P5 | Blocker | Requested IDs `T9XX-C`/`T9XX-C2` do not satisfy `scripts/validate_tasks.py:42,361–378`. Assign T927/T928 provisionally only after overseer approval; reserve 0229 migration after planned 0228. Every overlapping writer must be ordered; no hand-editing plan.lock. |
| P6 | High | PICK-042 email is resolved twice from mutable contact: `app/messaging/src/accepted_quote_email.rs:211–237`, `app/messaging/src/email.rs:762–806`; actual queued subject already contains pick UUID. Fix both queue eligibility and delivery, including retry. Other generic email routes need separate identity policy; do not silently use a pick-specific shared address for contact-wide optout or retry messages. `app/messaging/src/optout_email.rs:90–118,221–228`, `retries.rs:165,213–220`, `mode_state.rs:409–448`, `outbox_sender.rs:646`, `api.rs:347`. |
| P7 | High | `privacy.update_email` is deliberately separate, never a release/pick-code address (`docs/architecture/08-contact-vault.md:31–33`; `app/privacy/src/update_email.rs:93–147,235–273`). Existing rotation backlog and `rotate_batch` do not enumerate this table (`rotation_backlog.rs:43–72`, `vault.rs:767–804`); this is an additional apparent rotation gap, not an experimentally confirmed defect. Include it in approved scope or create a separately tracked pre-retirement blocker, and test old-key removal. |
| P8 | High | Day 31 is provider message-body deletion, not a job-contact purge (`app/messaging/src/purge.rs:1–5,69–71`; `docs/spec/privacy.md:11`). Under-13 (`app/intake/src/conversation.rs:367–413`), day-180 retention (`app/intake/src/purge.rs:238`), explicit delete (`app/privacy/src/purge.rs:458–477`) all reach `purge_contact`. Delete sealed captures and permanently invalidate generations in that transaction, retain consent phone and ledger/audit IDs. Do not use SMS body as a backfill source. Existing retention locks/hold semantics stay intact; if product wants per-job erasure rather than current contact-wide purge when all jobs eligible, log a separate ruling. |
| P9 | High | Initial regular release commits claim and notice before vault read; emergency reads before claim (`app/picks/src/release.rs:433–474`). Need verified snapshot completeness before claim, atomic binding/notice and no external plaintext before durable audit. D-1564 (`docs/decisions.md:1162`) must be reconciled rather than ignored. T925 races and lock order are prerequisites; its final code is not present here. |

### Explicit additional required writes not in the 20-file candidate split

- `app/payments/src/release_proof.rs:153–197` and `app/server/src/release_sink.rs:244–263`: replace independent-ID proof minting with validated binding; preserve Stripe/zero-fee and re-clear paths. C2 owns `app/picks/src/released_view.rs:91–169`, which must distinguish unauthorized (NotFound) from authorized purged (Removed) and preserve T925 locks; `app/picks/src/models.rs:389–407` if release binding changes. These cannot be omitted merely because the existing signature compiles.
- Both `app/messaging/src/accepted_quote_email.rs:211–237` queue eligibility and `app/messaging/src/email.rs:762–806` send resolution are in C2. `app/intake/src/accepted_quote.rs:50–97` already passes pick; review and change only if new typed contract requires it. `app/messaging/src/{optout_email,retries,mode_state,outbox_sender,api}.rs` above are conditional writes depending on separately approved contact-wide address policy; inventory all `homeowner_email`/`Field::Email` references. `app/privacy/src/models.rs:232–261` if new purpose/grant required; preserve T924's narrowed release grant.
- `app/privacy/src/update_email.rs:235–273` for update-email key rotation if implemented there. `app/privacy/src/reader.rs` and any other raw-contact writer must be inspected to ensure generic scrub/intake updates cannot change staged/released values (`docs/architecture/08-contact-vault.md:52`). `app/intake/src/models.rs:737,921` and job creation seam if explicit request→job binding needs a new API; not proven that existing APIs suffice.
- `tests/security/tests/vault_readers.rs:18–25,167–180,253–257`: add restrictions for readback and any new plaintext API (and report missing update/suppression readers as broader V07 follow-up if necessary), planted positive/negative vectors. Architecture layer test and Cargo dependencies only if approved authorization design requires changes. `docs/architecture.md:190,234`, `docs/architecture/08-contact-vault.md:37–59`, `docs/decisions.md`, `docs/test-design.md:330,454,497,558–587`, crate CLAUDE files, rotation runbook and plan artifacts via overseer. SQLx metadata if policy requires (archive has `.sqlx/`; inspect build mechanism before claiming).
- Existing fixture/test writes below cannot fit in the two records. Do not convert real-route tests to fake direct SQL authorization or weaken tests to meet budget.

## 3. Affected tests / decisions (inventory from call-site and test-design scans)

| Source | What must be preserved or changed with explicit decision |
|---|---|
| `app/privacy/src/api.rs:427,454,540–580` | Phone denial, per-pick audit, bare-connection check, purged Removed. Replace fabricated independent IDs with valid/invalid binding fixtures; keep negative forged combinations. |
| `app/privacy/src/contact_fields.rs:151–264` | Unknown/phoneless refusal, atomic name/address, AAD swap, purge, audit rollback, database failure. Existing contact-global contract stays for approved legacy uses; add scoped capture tests. |
| `app/privacy/src/vault.rs:1064` onward | Legacy email write/index/audit tests; retain if API remains for independently authorized non-pick use, otherwise approved replacement. |
| `tests/integration/tests/pick_contact_choice.rs:223–352` | TD-PICK-52 choice, sealed-only, kept pick, failed confirmation and rollback; change storage assertion to scoped sealed record, no global overwrite. |
| `app/server/tests/release_contact_choice.rs:166–176,239–245,301–319` | Real release and re-release fixtures must seed legitimate scoped captures and email choice. |
| `app/server/tests/address_rerelease.rs:464–606` | TD-INT-39 emergency wait/reclear, no duplicates, stale/purged request refusal; use same job capture. |
| `app/server/tests/released_view.rs:35–45`; `app/picks/src/tests/released_view.rs:4` | Session mint, unreleased refusal and role/status predicates. |
| `tests/security/tests/release_proof_compile_fail.rs:3`; `tests/security/tests/vault_readers.rs:18–25,253–257`; `tests/security/ui/forge_session_proof_business.rs` | Existing unforgeability and reader restriction; extend, never relax. |
| `tests/integration/tests/call_pins.rs`, `voice_calls.rs`, `call_start.rs`; `docs/test-design.md:531` | CALL-005 A attestation, second bad PIN, bound current line, retries, no other contact; fixture updates may be necessary. |
| `tests/integration/tests/accepted_quote_email.rs`; `docs/test-design.md:454` | Real accepted quote email and no email cases, idempotence, queued delivery to same pick's address. |
| `tests/integration/tests/update_email_choice.rs`, `update_email_sends.rs`, `data_request_link_email.rs`; `docs/architecture/08-contact-vault.md:31–33` | Update row replacement/confirmation/bounce/no disclosure; data request still confirmed address only. |
| `tests/integration/tests/retention_purge_races.rs`, `retention_purge.rs`, `retention_deletes.rs`, `under_13_purge_complete.rs`, `under_13_purge_job_data.rs`, `delete_message_bodies.rs`; `docs/test-design.md:560,575` | 179/180-day boundary, holds and race, under-13 atomic clear, day-31 body delete unaffected, consent/ledger retention. |
| `app/server/tests/rotate_keys_command.rs:178,229–323`; `docs/test-design.md:581` | Rotation converges, bounded batches, actual backlog, v1 retirement; include job/pick/update seals and race with purge. |
| `tests/integration/tests/release_fraud_race.rs` (T925 pattern), proposed T925/T926 tests (`docs/decisions.md:3140`) | Retain all prerequisite fixes and re-run. |

Decision ledger references: D-079 retention (`docs/decisions.md:95`), D-093 readers (`:121`), D-214 delete (`:302`), D-440 no on-site (`:594`), D-753 audit and proof (`:792`), D-1563/1564 release/reclear (`:1161–1162`), D-1739 released view (`:1240`), D-1761 contact choice (`:1258`), D-1839 retention locks (`:1305`), D-1894/1895 fixture permissions (`:1336–1337`), D-3431 retention guard (`:1942`), D-3459 global email (`:1974`), D-4727 update address (`:2502`), D-5420 rotation backlog (`:2786`), D-6190 writes (`:3137`), D-6194 Gate C (`:3140`). Reserve a new overseer decision number; do not invent an adopted decision. Refund/dispute after legitimate release remains a product ruling under T925; keep existing authorized behavior unless the ruling changes it, never resurrect a purged generation or broaden access.

## 4. Can't tell / residual work

- Final T924–926 implementations, exact new lock order and test results are not in the archive; reconcile at claim time. Production database row counts, verified historical provenance, timing and size of actual diff, and context percentage from generated prompt are unknown. Estimated task caps are ceilings, not measurements.
- A comprehensive exact line-by-line test/fixture closure is not proven: the listed source/test-design anchors and direct scans expose sufficient blockers to reject the current cap. Paths listed without line numbers identify candidate suites, not a claim that every assertion must change.
- Need explicit approval of mapping for multi-job requests, independently authorized non-pick email purpose, legacy reauthorization/refunds, post-release dispute/refund visibility, and inter-module authorization design. Do not guess.
- Task IDs in output follow the requested placeholders. Validation output is included separately; no claim of validator pass. The first run also rejects 14 requirements and 8 test-design entries per task (limits 12 and 6). A diagnostic second run substitutes numeric IDs and reduces reference lists only to expose deeper graph errors; it does not approve dropping any coverage. No external sources used.


---

# Source file: `TASKS.json`

```json
[
  {
    "id": "T9XX-C",
    "slug": "vault-job-contact-capture",
    "title": "privacy: scoped job contact capture and purge generation",
    "goal": "D-6194 part C candidate, HOLD pending NOTES P1\u2013P9 and expanded ownership. Capture immutable job-scoped name/address at intake and per-pick email at choice, purge generation and audited rotation. Vectors first. No legacy fallback. Run full E2E on the first core change.",
    "type": "build",
    "phase": 1,
    "stage": "5",
    "module": "privacy",
    "deps": [
      "T924",
      "T925",
      "T926"
    ],
    "model": "claude-opus-5-5",
    "effort": "high",
    "reviewer_model": "claude-opus-5-5",
    "review_areas": [
      "privacy",
      "security",
      "money"
    ],
    "owns": [
      "migrations/0229_privacy_job_capture.sql",
      "app/privacy/src/vault.rs",
      "app/privacy/src/api.rs",
      "app/privacy/src/contact_fields.rs",
      "app/intake/src/conversation.rs",
      "app/portals/src/pick_flow.rs",
      "app/privacy/src/purge.rs",
      "app/privacy/src/rotation_backlog.rs",
      "app/privacy/src/update_email.rs",
      "tests/integration/tests/vault_job_capture.rs"
    ],
    "reads": [
      "docs/code-docs.md",
      "docs/spec/privacy.md",
      "docs/spec/quotes-pick.md",
      "docs/spec/calls.md",
      "docs/architecture.md",
      "docs/handoff/drafts/CR-VAULT/CR-VAULT-findings.md"
    ],
    "requirements": [
      "PRIV-001",
      "PRIV-002",
      "PRIV-003",
      "PRIV-004",
      "PRIV-005",
      "PRIV-007",
      "PRIV-011",
      "PRIV-024",
      "PICK-018",
      "PICK-022",
      "PICK-023",
      "PICK-024",
      "PICK-042",
      "CALL-005"
    ],
    "tests": [
      "TD-PRIV-01",
      "TD-PRIV-03",
      "TD-PRIV-18",
      "TD-PRIV-30",
      "TD-PICK-48",
      "TD-PICK-52",
      "TD-INT-39",
      "TD-CALL-05"
    ],
    "decisions": [
      "D-6190",
      "D-6194",
      "D-3459",
      "D-753",
      "D-1739",
      "D-1839",
      "D-4727",
      "D-5420"
    ],
    "cites": [
      "app/intake/src/conversation.rs:540",
      "app/portals/src/pick_flow.rs:1549",
      "app/privacy/src/purge.rs:397",
      "app/privacy/src/vault.rs:767"
    ],
    "budget": {
      "files": 10,
      "lines": 600,
      "context_pct": 35
    },
    "checks": [
      "Ci",
      "Twin",
      "Ally"
    ],
    "branch": "claude/task/T9XX-C-vault-job-contact-capture",
    "prompt": "kit/prompts/T9XX-C.md",
    "acceptance": "After approved expansion, all C draft vectors pass; scoped storage and purge/rotation are atomic and audited, no historical fallback. Existing test changes only under logged ruling. Full Ci/Twin/Ally and E2E green. Any unowned required write is PLAN GAP, no claim."
  },
  {
    "id": "T9XX-C2",
    "slug": "vault-bound-contact-release",
    "title": "privacy: bound release, re-view, call readback and quote email",
    "goal": "D-6194 part C candidate, HOLD pending NOTES P1\u2013P9 and expanded ownership. Validate immutable release authority, read frozen job/pick fields for initial/re-view and readback, and resolve accepted quote email by exact pick at queue and send. Vectors V01 V02 V07 first; preserve T925 locks. Run full E2E on the first core change.",
    "type": "build",
    "phase": 1,
    "stage": "5",
    "module": "privacy",
    "deps": [
      "T924",
      "T925",
      "T926",
      "T9XX-C"
    ],
    "model": "claude-opus-5-5",
    "effort": "high",
    "reviewer_model": "claude-opus-5-5",
    "review_areas": [
      "privacy",
      "security",
      "money"
    ],
    "owns": [
      "app/privacy/src/api.rs",
      "app/privacy/src/released_reader.rs",
      "app/privacy/src/readback_reader.rs",
      "app/picks/src/release.rs",
      "app/picks/src/released_view.rs",
      "app/calls/src/routing.rs",
      "app/calls/src/pins.rs",
      "app/messaging/src/email.rs",
      "app/messaging/src/accepted_quote_email.rs",
      "tests/integration/tests/vault_snapshot_release.rs"
    ],
    "reads": [
      "docs/code-docs.md",
      "docs/spec/privacy.md",
      "docs/spec/quotes-pick.md",
      "docs/spec/calls.md",
      "docs/architecture.md",
      "docs/handoff/drafts/CR-VAULT/CR-VAULT-findings.md"
    ],
    "requirements": [
      "PRIV-001",
      "PRIV-002",
      "PRIV-003",
      "PRIV-004",
      "PRIV-005",
      "PRIV-007",
      "PRIV-011",
      "PRIV-024",
      "PICK-018",
      "PICK-022",
      "PICK-023",
      "PICK-024",
      "PICK-042",
      "CALL-005"
    ],
    "tests": [
      "TD-PRIV-01",
      "TD-PRIV-03",
      "TD-PRIV-18",
      "TD-PRIV-30",
      "TD-PICK-48",
      "TD-PICK-52",
      "TD-INT-39",
      "TD-CALL-05"
    ],
    "decisions": [
      "D-6190",
      "D-6194",
      "D-3459",
      "D-753",
      "D-1739",
      "D-1839",
      "D-4727",
      "D-5420"
    ],
    "cites": [
      "app/privacy/src/api.rs:139",
      "app/privacy/src/released_reader.rs:34",
      "app/picks/src/release.rs:433",
      "app/calls/src/pins.rs:438",
      "app/messaging/src/email.rs:762"
    ],
    "budget": {
      "files": 10,
      "lines": 600,
      "context_pct": 38
    },
    "checks": [
      "Ci",
      "Twin",
      "Ally"
    ],
    "branch": "claude/task/T9XX-C2-vault-bound-contact-release",
    "prompt": "kit/prompts/T9XX-C2.md",
    "acceptance": "After approved expansion all V01/V02/V07 integration vectors and prerequisite race pins pass, paid/free genuine positive controls, no wrong-job plaintext, no phone, no stale generation, accepted quote sends exact pick address only. Existing tests preserved or changed only under logged decision. Full Ci/Twin/Ally and E2E green; Gate C remains blocked until complete closure."
  }
]
```

---

# Source file: `T9XX-C.md`

# T9XX-C — scoped capture, sealing, generation and retention (candidate; HOLD)

## Worker: read first

1. Read `NOTES.md`, D-6194 and D-6190 (`docs/decisions.md:3137–3140`), authoritative spec, CLAUDE and constitution. Do not claim until overseer resolves P1–P9 and approves expanded ownership. Both C tasks wait on T925/T926; verify T924's phone-field and parser fixes too. Rebase citations against merged prerequisites. Use fake values only.
2. First write failing integration vectors against unchanged main; passing vectors remain pins, record results. C and C2 are one Gate C delivery, not independently safe for real traffic. **Run full E2E on the first core change.** No test weakening or unapproved fixture changes. D-1894 forbids casually minting release proofs in tests (`docs/decisions.md:1336`).
3. Preserve all contact-wide behavior explicitly permitted for non-release purposes, but no release fallback to it. Resolve request→job association, legacy backfill and independent email-purpose policy before code.

## Change map / required writes

| Owned path:line (new file marked new) | Change / contract |
|---|---|
| `migrations/0229_privacy_job_capture.sql` (new) | Privacy-only schema, generation, sealed job/request/pick capture, immutable release binding and indexes. No cross-schema FK. |
| `app/privacy/src/vault.rs:135–181,437–479,626–667,767–804` | Typed AAD, audited scoped opens, bounded rotation, no phone or on-site in snapshots. |
| `app/privacy/src/api.rs:97–145,272–285` | Export scoped write APIs and opaque authority contract; retain bare/audit guarantees. Shared with C2. |
| `app/privacy/src/contact_fields.rs:34–55` | Atomic capture with exact request/job ownership and generation; no returned plaintext. |
| `app/intake/src/conversation.rs:540–570,579–605` | Use authoritative request mapping; write scoped capture in existing retention transaction before address event. |
| `app/portals/src/pick_flow.rs:1549–1572` | Bind shared address to exact new pick; kept choice cannot overwrite; same transaction. |
| `app/privacy/src/purge.rs:397–430,458–477` | Lock contact even if global fields already null; delete all scoped ciphertext and invalidate generation atomically. |
| `app/privacy/src/rotation_backlog.rs:36–72` | Include every new sealed field; include update-email rotation or track explicit separate blocker. |
| `app/privacy/src/update_email.rs:235–273` | Maintain separate purpose and key rotation with row replacement races handled. |
| `tests/integration/tests/vault_job_capture.rs` (new) | Storage, V01/V02 baseline and lifecycle vectors. |

Required but outside owns: authoritative request→job creation seam (`app/intake/src/models.rs:737,921`), legacy test/fixture changes, docs and plan updates, any SQLx metadata, full closure in NOTES section 2. **PLAN GAP**, not permission to edit those files.

## Migration and backfill

0229 after planned 0228. Use privacy schema only; no data decrypt in SQL. Illustrative schema (adapt to actual owner ruling):

- Add `contact.purge_generation bigint NOT NULL DEFAULT 0 CHECK (purge_generation >= 0)`; monotonically increment under contact lock on a real purge; reject overflow, never reset. For an already-purged/no-data contact, idempotent repeat may keep generation, but only if all scoped fields and pending captures are also absent. A concurrent capture must not bypass the purge lock. Generation alone is not a substitute for erasing ciphertext.
- `privacy.job_capture` immutable row ID, contact UUID, exact job UUID (or separate request staging row before job exists), request UUID, generation, version, encrypted name/address, generated oldest key version, unique (job, generation, version), index contact/generation. Distinct staging and job namespaces; explicit binding from authoritative request mapping. Never rely on current contact ID for provenance.
- `privacy.pick_email` immutable row ID, pick/job/business/contact/generation, encrypted email, unique pick, version index; no phone, no plaintext or email digest unless a separately justified purpose requires it.
- `privacy.release_binding` unique pick, job/business/contact/generation, capture ID, optional pick_email ID, paid/free basis, immutable IDs. Local FK or exact tuple constraint to prevent swapping capture/pick email; ensure removal of ciphertext doesn't remove the tombstone needed for old views. No FK into other schemas. Record only non-PII IDs in audit/task payloads. Use schema-local grants following `migrations/0036_privacy_vault.sql:11–33`.
- Existing releases are not provably reconstructible from current contact. Mark legacy IDs as unresolved through authoritative enumeration, not cross-schema migration SQL. Readers fail closed with no fallback. Backfill only explicitly reauthorized exact job/pick fields, audited and resealed within privacy. For paid legacy picks, no silent second charge. Resolve with owner-approved refund/remediation workflow. No production cutover before zero unverified releasable rows; don't delete audit or payment ledger. Never replay old SMS bodies. Stop writers/workers during incompatible deploy; rollback cannot re-enable old mutable read path; use forward fix or stay closed.

## Code sketches (unrun, contract-level)

```rust
// private fields; authority constructors restricted by approved module design.
// Request capture may precede job; mapping is not guessed from latest contact.
store_job_capture(tx, vault, verified_job_scope, name, address).await?;
store_pick_email(tx, vault, verified_pick_scope, email).await?;
// lock contact, ensure scope.generation == contact.generation, seal with
// table/column/immutable row UUID/key version AAD; audit writes in same tx.
// Never store phone in either table; never return opened values from writes.
```

Reuse `Vault::seal_at/open_at` via closed typed wrappers (`vault.rs:135–236`), not arbitrary external table/column strings. Copying ciphertext across rows must fail. For legitimate staging→job transfer, decrypt only inside privacy and audit the read under explicitly approved purpose, reseal fresh nonce/row AAD; no plaintext outside privacy. Capture correction creates new version and cannot alter an already bound release. Use an authenticated scope for each write; an arbitrary caller-supplied job ID is not enough.

Purge: retain existing homeowner/retention lock order (`conversation.rs:554–563`, `purge.rs:387–393`); contact lock then scoped rows in consistent order. If purge wins, old generation cannot be bound or reopened, even if contact later has new data. If release wins, audit and release linearization must respect T925; later purge removes ciphertext. Day 31 deletes message bodies only (`app/messaging/src/purge.rs:1–5`); keep that path unchanged. Under-13 and delete-my-data use common purge; holds preserve existing 180-day behavior. Do not purge independently on individual job close unless separately authorized.

Rotation: `rotate_batch` returns sum including scoped captures and pick emails and separately purposed update email; `rotation_backlog.vault` mirrors predicates exactly (`rotation_backlog.rs:43–72`). Select bounded rows, recheck under lock after selection, preserve IDs/generation, audit per opened field and count; never recreate a deleted row. Existing `rotate_business_batch`, `rotate_photos` remain separate. Rotate v1→v2 with both keys then prove v1-only backlog zero, retire v1, prove data reads, purge and retry work. Fail closed on unknown or missing version; do not report success from skipped rows. Existing `app/server/src/rotate_keys.rs:162–225` consumes counts, test actual command.

## Numbered test table

| # | Vector / requirement | Setup and positive/negative assertions |
|---|---|---|
| 1 | V02 TD-PRIV-30 | Same phone, jobs A/B; A captured at 12 Test St, B at 34 Example Ave; immutable A unchanged, legitimate B new value; test capture before job and multiple jobs. |
| 2 | V01 TD-PICK-52 | A released with first@example.invalid, B pending with second@example.invalid, then cancel B; A binding stable; keep original choice on same-pick retry, no duplicate audit. |
| 3 | V02 TD-PRIV-03/18 | Purge A contact; assert ciphertext gone, generation changed, consent phone remains; new B capture cannot revive A; repeat purge idempotently; barrier races purge/write/rotation, no sleeps. |
| 4 | TD-INT-39 | Emergency release awaits its own address; B answer cannot satisfy A, exact A answer releases once; stale final/expired request writes nothing. |
| 5 | TD-PRIV-01/30 | Swap ciphertext rows/columns fails; wrong generation/ownership refused; inject audit/transaction failure and verify rollback; no plaintext outside privacy or logs. |
| 6 | PRIV-024 | Real rotate command v1/v2 mixed capture/email/update rows; backlog zero only after all moved, v2 alone reads; purge between select/update cannot resurrect. |
| 7 | PRIV-007/011, INT-038, PRIV-027 | 179 vs 180 days and hold; under-13/delete clear snapshots; day-31 provider body gone but live valid snapshot remains; no ledger/phone removal contrary to consent policy. |
| 8 | migration | Upgrade fixture with ambiguous old release, pending pick, purged contact; no historical plaintext opens; positive new scoped record works; schema/role restrictions. |

End-to-end assertions 1–2 initially reproduce against existing route, then remain red until C2 activation if necessary; no task is declared green by disabling or ignoring them. This is another reason an approved staged test/claim split is required.

## Traps / budget

Ten candidate files, 600 changed lines ceiling, context estimate 35% unmeasured. Schema ~65, crypto and rotation ~180, capture/write paths ~150, purge ~45, tests ~200 = ~640 before docs/fixture edits. Estimate exceeds cap; do not compress away checks. Request expanded ordered tasks. No direct cross-schema SQL, no dynamic SQL, no extra reader, no raw email logging. Preserve T924 grants and T925 race fixes. Existing test changes require D-6194 follow-up decision recorded first (NOTES section 3).

## Commands (worker, after approved plan; not run)

```sh
python scripts/validate_tasks.py
cargo test -p askhava-privacy
cargo test -p askhava-integration --test vault_job_capture
cargo test -p askhava-integration --test retention_purge_races
cargo test -p askhava-server --test rotate_keys_command
cargo test -p askhava-integration --test pick_contact_choice
npx playwright test --config tests/e2e/playwright.config.ts
```

Run actual Ci/Twin/Ally workflows and full E2E at first core change, then final; verify package/test target names on merged tree. No live providers.


---

# Source file: `T9XX-C2.md`

# T9XX-C2 — release, re-view, call read-back and delivery cutover (candidate; HOLD)

## Worker: read first

Read NOTES and C first. Do not claim until approved ownership/authorization design, T925/T926 and C complete, T924 verified. D-6194 supersedes D-3459; D-6190 required-write closure. **Run full E2E on the first core change.** Baseline integration vectors first, using approved real proof path; do not invent a new test mint outside privacy (`docs/decisions.md:1336–1337`). Fake data/stand-ins only.

## Change map

| Candidate owned path:line | Change |
|---|---|
| `app/privacy/src/api.rs:97–145,272–285` | Release authority must bind paid/free basis and exact immutable tuple; no independent IDs accepted as authorization. |
| `app/privacy/src/released_reader.rs:34–69` | Validate proof/business/tuple/current authority/generation inside authorized read; no global fallback. |
| `app/privacy/src/readback_reader.rs:123–133` | Open frozen capture for exact current line/pick/business; preserve first-name/street truncation. |
| `app/picks/src/release.rs:399–489,589–611` | Atomic authorization, capture binding, claim and notice; emergency exact-job wait. |
| `app/picks/src/released_view.rs:91–169` | Preserve T925 role/status locks and map invalid vs purged distinctly. |
| `app/calls/src/routing.rs:377–406,459–481` | Carry exact job and immutable release/line identity, not just homeowner. |
| `app/calls/src/pins.rs:421–453` | Retry uses exact line binding and current eligibility. |
| `app/messaging/src/email.rs:762–806` | Accepted quote send resolves by exact pick subject and recipient. |
| `app/messaging/src/accepted_quote_email.rs:211–237` | Same pick-scoped address check at queue time. |
| `tests/integration/tests/vault_snapshot_release.rs` (new) | V01/V02/V07 and downstream integration vectors. |

Required outside owns: `app/payments/src/release_proof.rs:153–197`, `app/server/src/release_sink.rs:244–263`, scanner `tests/security/tests/vault_readers.rs:18–25`, fixture suites, docs; see NOTES section 2. **PLAN GAP**, do not bypass with raw UUIDs or weaken tests. No migration in C2 if C's schema suffices; otherwise assign separately approved next migration and owner.

## Migration and backfill

C's 0229 is the only proposed migration. Before turning on cutover, prove each new active release has a valid generation and correct immutable capture; historical unverifiable records stay withheld. Existing notice/retry/outbox tasks are validated using exact subject IDs, never current global contact; pending legacy messages with no proven recipient are withheld, not rerouted. Prevent rollback into old release logic.

## Code sketches (unrun)

```rust
// Conceptual authority; private constructor only through approved composition.
// All facts obtained from actual module APIs and their locks, never form IDs.
struct BoundRelease { /* pick, job, business, contact, generation, capture, email_choice, basis */ }
// payment clearance consumes Releasable; mint from validated bound release,
// not mint(cleared, arbitrary_contact). Vault independently verifies its registry.
// On re-view, validate current role and status under T925 lock protocol.
let result = privacy::read_released(/* opaque bound access, exact scope, fields */).await?;
// Return only committed audited result; authorized purged => Removed,
// any mismatched tuple/unauthorized state => NotFound, no plaintext.
```

Authority design constraint: `privacy` is lower-level and may not query another module's tables (`docs/architecture.md:190,234`). Do not implement illustrative joins. Approved design must demonstrate that only composition can issue authoritative capability using module APIs, with privacy-local scope registry, and that current state is linearized with the actual open. A token that simply packages caller-controlled UUIDs is not a fix. If composition cannot guarantee this without a new boundary, stop and obtain architecture ruling. Keep existing compile-fail protections for private/non-Clone proof and all denied grants. Validate field set before open; never phone, onsite or update address. Refuse/audit invalid grants without opening any field.

D-753 bare connection and durable audit (`app/privacy/src/vault.rs:626–667`) must remain: start owned transaction after checking bare, obtain approved locks, validate, decrypt inside privacy, write exact per-field counts/audit and pick subject, commit before returning plaintext. Never return to caller inside an outer transaction that can roll back audit. For initial release, completeness check can use sealed metadata; commit binding and claim/notice atomically without exposing plaintext, then audited read with fresh current authority. If post-claim read fails, fail closed and reconcile without another charge/notice; clarify D-1564 ordering. For emergency, missing exact-job address enters existing wait; re-clear via payment proof and exact generation, no early business plaintext. Preserve T925 cancel/dispute/demotion/close ordering.

Masked calls: carry exact line/job/business/pick binding through `routing.rs` and `pins.rs`; if line schema lacks exact pick, require unambiguous immutable mapping at creation, not latest paid pick lookup. No detail for stale closed/reassigned line, mismatched business, stale generation or non-A attestation; preserve valid PIN bridge only under CALL-005/009/010 rules. Retain phone only for authorized masked bridge, never in readback. On retry revalidate all; no phone or email in words.

Email: accepted-quote outbox already stores `facts.pick` as its subject (`accepted_quote_email.rs:222–236`). Use exact scoped email in both prequeue and send; validate contact, pick and generation, no update-email fallback. Support accepted quote after Confirm even if emergency awaits address: use authorized pick email, not requirement that address release exists; check paid/free and valid pick choice with approved authorization. Keep idempotency key and template. Unrelated generic email flows require independent product decision. `privacy.update_email` remains only update/data-request purpose, row replacement/confirmation/bounce unchanged. No email to wrong recipient after retry, purge or canceled choice.

Dispute/refund: T925 prevents releases when cancellation/dispute commits first; for legitimate historical release, pin currently authorized status behavior, do not invent policy for post-release refund/dispute. No rerelease of old generation, no replacement address, no repeat charge. Preserve holds/ledger and existing role restrictions.

## Numbered integration test table

| # | Vector | Assertions |
|---|---|---|
| 1 | V01 real paid A / unpaid B | A shares first@example.invalid; B shares second@example.invalid before confirm; A's authenticated view and accepted-quote queue/send/retry only use A; cancel B, repeat. No B plaintext in A's outputs. Positive B after legitimate payment. |
| 2 | V02 two properties | A paid at 12 Test St, later B unpicked at 34 Example Ave, same phone; A initial and re-view/readback stable; B cannot release; legitimate paid/free B gets B. |
| 3 | V02 purge | A authorized before purge; after purge Removed/no read rows, no call readback, no queued email delivery; new B after purge stays separate; A never reappears. |
| 4 | V07 mismatches | Valid proof A with B contact, another business, nonexistent/unreleased pick, wrong job, stale generation, wrong choice/field set; no plaintext or successful vault read audit. Genuine A view works, correct audit actor/pick/count. Use approved in-crate negative capability fixtures plus real routed integration. |
| 5 | V07 mint | Attempt mismatched clearance/contact/job/business, invalid paid evidence and missing zero-fee decision; rejected before claim/notice/line; valid paid and free work. Compile-fail forged private capability unchanged. |
| 6 | V07 current access | Barrier demotion/cancel/dispute/line close between preliminary check and vault open, committed-first gives no plaintext; no sleeps; preserve T925 tests. |
| 7 | CALL-005 | A-attested business line with two bad PINs reads A's first name/street only; retry same binding; no A detail on wrong/stale line or non-A call; no email/phone. |
| 8 | PICK-042 | Queue A before B, send after B; A-only recipient and one idempotent send; no shared email for call choice; update email not a substitute; bounced/replaced update behavior unchanged. |
| 9 | TD-INT-39 | Emergency A paid before address, B has address, A stays waiting; exact A answer releases once, repeated events no charge/notice duplicates. |
| 10 | audit/architecture | Audit failure no plaintext; explicit phone/onsite denial; planted disallowed readers fail scanner; test same role/status positive path and no logged PII. |

## Traps / budget

10 candidate owned files, 600 lines ceiling, 38% context estimate unmeasured. Approximate authority+release 220–300, readers 90–130, calls 70–100, email 50–90, tests 180–250 = 610–870 before omitted files. Not fit. Require plan expansion; do not suppress tests, use dynamic SQL, or preserve an unsafe legacy fallback. Log decision for every altered test contract (NOTES section 3).

## Commands (worker; not run)

```sh
python scripts/validate_tasks.py
cargo test -p askhava-integration --test vault_snapshot_release
cargo test -p askhava-server --test release_contact_choice
cargo test -p askhava-server --test address_rerelease
cargo test -p askhava-integration --test accepted_quote_email
cargo test -p askhava-integration --test call_pins
cargo test -p askhava-integration --test release_fraud_race
cargo test -p askhava-security --test vault_readers
npx playwright test --config tests/e2e/playwright.config.ts
```

Run full Ci/Twin/Ally, verify test package names and actual post-prerequisite race targets. Gate C waits on both tasks and all additional approved closure tasks.


---

# Source file: `VALIDATION.txt`

```text
Command: python scripts/validate_tasks.py --tasks /mnt/data/vault_plan_output/validation-input.tmp.json
ERROR T9XX-C (vault-job-contact-capture): id must look like T001
ERROR T9XX-C (vault-job-contact-capture): requirements 14 over the limit of 12
ERROR T9XX-C (vault-job-contact-capture): tests 8 over the limit of 6
ERROR T9XX-C2 (vault-bound-contact-release): id must look like T001
ERROR T9XX-C2 (vault-bound-contact-release): requirements 14 over the limit of 12
ERROR T9XX-C2 (vault-bound-contact-release): tests 8 over the limit of 6
Tasks: 868
By type: audit 7, build 540, cleanup 9, docs 35, gate 8, harness 269
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 432, 6 75, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 766, claude-sonnet-5-5 94
Opus reviewer: 855
Requirements in docs/spec: 0
Test-design entries: 0
Errors: 6
Exit code: 1

Diagnostic only: numeric IDs T927/T928, narrower reference lists, no ownership changes; not the submitted records.
ERROR T704 and T927 can run in either order but both own app/intake/src/conversation.rs / app/intake/src/conversation.rs
ERROR T830 and T927 can run in either order but both own app/privacy/src/rotation_backlog.rs / app/privacy/src/rotation_backlog.rs
ERROR T126 and T927 can run in either order but both own app/ / app/privacy/src/vault.rs
ERROR T126 and T927 can run in either order but both own app/ / app/privacy/src/contact_fields.rs
ERROR T126 and T927 can run in either order but both own app/ / app/intake/src/conversation.rs
ERROR T126 and T927 can run in either order but both own app/ / app/portals/src/pick_flow.rs
ERROR T126 and T927 can run in either order but both own app/ / app/privacy/src/purge.rs
ERROR T126 and T927 can run in either order but both own app/ / app/privacy/src/rotation_backlog.rs
ERROR T126 and T927 can run in either order but both own app/ / app/privacy/src/update_email.rs
ERROR T126 and T928 can run in either order but both own app/ / app/privacy/src/released_reader.rs
ERROR T126 and T928 can run in either order but both own app/ / app/privacy/src/readback_reader.rs
ERROR T126 and T928 can run in either order but both own app/ / app/picks/src/release.rs
ERROR T126 and T928 can run in either order but both own app/ / app/picks/src/released_view.rs
ERROR T126 and T928 can run in either order but both own app/ / app/calls/src/routing.rs
ERROR T126 and T928 can run in either order but both own app/ / app/calls/src/pins.rs
ERROR T126 and T928 can run in either order but both own app/ / app/messaging/src/email.rs
ERROR T126 and T928 can run in either order but both own app/ / app/messaging/src/accepted_quote_email.rs
ERROR T126 and T927 can run in either order but both own migrations/ / migrations/0229_privacy_job_capture.sql
ERROR T237 and T927 can run in either order but both own app/ / app/privacy/src/vault.rs
ERROR T237 and T927 can run in either order but both own app/ / app/privacy/src/contact_fields.rs
ERROR T237 and T927 can run in either order but both own app/ / app/intake/src/conversation.rs
ERROR T237 and T927 can run in either order but both own app/ / app/portals/src/pick_flow.rs
ERROR T237 and T927 can run in either order but both own app/ / app/privacy/src/purge.rs
ERROR T237 and T927 can run in either order but both own app/ / app/privacy/src/rotation_backlog.rs
ERROR T237 and T927 can run in either order but both own app/ / app/privacy/src/update_email.rs
ERROR T237 and T928 can run in either order but both own app/ / app/privacy/src/released_reader.rs
ERROR T237 and T928 can run in either order but both own app/ / app/privacy/src/readback_reader.rs
ERROR T237 and T928 can run in either order but both own app/ / app/picks/src/release.rs
ERROR T237 and T928 can run in either order but both own app/ / app/picks/src/released_view.rs
ERROR T237 and T928 can run in either order but both own app/ / app/calls/src/routing.rs
ERROR T237 and T928 can run in either order but both own app/ / app/calls/src/pins.rs
ERROR T237 and T928 can run in either order but both own app/ / app/messaging/src/email.rs
ERROR T237 and T928 can run in either order but both own app/ / app/messaging/src/accepted_quote_email.rs
ERROR T237 and T927 can run in either order but both own migrations/ / migrations/0229_privacy_job_capture.sql
ERROR T237 and T927 can run in either order but both own tests/integration/tests/ / tests/integration/tests/vault_job_capture.rs
ERROR T237 and T928 can run in either order but both own tests/integration/tests/ / tests/integration/tests/vault_snapshot_release.rs
ERROR T238 and T927 can run in either order but both own app/ / app/privacy/src/vault.rs
ERROR T238 and T927 can run in either order but both own app/ / app/privacy/src/contact_fields.rs
ERROR T238 and T927 can run in either order but both own app/ / app/intake/src/conversation.rs
ERROR T238 and T927 can run in either order but both own app/ / app/portals/src/pick_flow.rs
ERROR T238 and T927 can run in either order but both own app/ / app/privacy/src/purge.rs
ERROR T238 and T927 can run in either order but both own app/ / app/privacy/src/rotation_backlog.rs
ERROR T238 and T927 can run in either order but both own app/ / app/privacy/src/update_email.rs
ERROR T238 and T928 can run in either order but both own app/ / app/privacy/src/released_reader.rs
ERROR T238 and T928 can run in either order but both own app/ / app/privacy/src/readback_reader.rs
ERROR T238 and T928 can run in either order but both own app/ / app/picks/src/release.rs
ERROR T238 and T928 can run in either order but both own app/ / app/picks/src/released_view.rs
ERROR T238 and T928 can run in either order but both own app/ / app/calls/src/routing.rs
ERROR T238 and T928 can run in either order but both own app/ / app/calls/src/pins.rs
ERROR T238 and T928 can run in either order but both own app/ / app/messaging/src/email.rs
ERROR T238 and T928 can run in either order but both own app/ / app/messaging/src/accepted_quote_email.rs
ERROR T238 and T927 can run in either order but both own migrations/ / migrations/0229_privacy_job_capture.sql
ERROR T238 and T927 can run in either order but both own tests/integration/tests/ / tests/integration/tests/vault_job_capture.rs
ERROR T238 and T928 can run in either order but both own tests/integration/tests/ / tests/integration/tests/vault_snapshot_release.rs
ERROR T239 and T927 can run in either order but both own app/ / app/privacy/src/vault.rs
ERROR T239 and T927 can run in either order but both own app/ / app/privacy/src/contact_fields.rs
ERROR T239 and T927 can run in either order but both own app/ / app/intake/src/conversation.rs
ERROR T239 and T927 can run in either order but both own app/ / app/portals/src/pick_flow.rs
ERROR T239 and T927 can run in either order but both own app/ / app/privacy/src/purge.rs
ERROR T239 and T927 can run in either order but both own app/ / app/privacy/src/rotation_backlog.rs
ERROR T239 and T927 can run in either order but both own app/ / app/privacy/src/update_email.rs
ERROR T239 and T928 can run in either order but both own app/ / app/privacy/src/released_reader.rs
ERROR T239 and T928 can run in either order but both own app/ / app/privacy/src/readback_reader.rs
ERROR T239 and T928 can run in either order but both own app/ / app/picks/src/release.rs
ERROR T239 and T928 can run in either order but both own app/ / app/picks/src/released_view.rs
ERROR T239 and T928 can run in either order but both own app/ / app/calls/src/routing.rs
ERROR T239 and T928 can run in either order but both own app/ / app/calls/src/pins.rs
ERROR T239 and T928 can run in either order but both own app/ / app/messaging/src/email.rs
ERROR T239 and T928 can run in either order but both own app/ / app/messaging/src/accepted_quote_email.rs
ERROR T239 and T927 can run in either order but both own migrations/ / migrations/0229_privacy_job_capture.sql
ERROR T239 and T927 can run in either order but both own tests/integration/tests/ / tests/integration/tests/vault_job_capture.rs
ERROR T239 and T928 can run in either order but both own tests/integration/tests/ / tests/integration/tests/vault_snapshot_release.rs
ERROR T142 and T927 can run in either order but both own app/ / app/privacy/src/vault.rs
ERROR T142 and T927 can run in either order but both own app/ / app/privacy/src/contact_fields.rs
ERROR T142 and T927 can run in either order but both own app/ / app/intake/src/conversation.rs
ERROR T142 and T927 can run in either order but both own app/ / app/portals/src/pick_flow.rs
ERROR T142 and T927 can run in either order but both own app/ / app/privacy/src/purge.rs
ERROR T142 and T927 can run in either order but both own app/ / app/privacy/src/rotation_backlog.rs
ERROR T142 and T927 can run in either order but both own app/ / app/privacy/src/update_email.rs
ERROR T142 and T928 can run in either order but both own app/ / app/privacy/src/released_reader.rs
ERROR T142 and T928 can run in either order but both own app/ / app/privacy/src/readback_reader.rs
ERROR T142 and T928 can run in either order but both own app/ / app/picks/src/release.rs
ERROR T142 and T928 can run in either order but both own app/ / app/picks/src/released_view.rs
ERROR T142 and T928 can run in either order but both own app/ / app/calls/src/routing.rs
ERROR T142 and T928 can run in either order but both own app/ / app/calls/src/pins.rs
ERROR T142 and T928 can run in either order but both own app/ / app/messaging/src/email.rs
ERROR T142 and T928 can run in either order but both own app/ / app/messaging/src/accepted_quote_email.rs
ERROR T142 and T927 can run in either order but both own migrations/ / migrations/0229_privacy_job_capture.sql
ERROR T680 and T927 can run in either order but both own app/intake/src/conversation.rs / app/intake/src/conversation.rs
ERROR T685 and T928 can run in either order but both own app/messaging/src/email.rs / app/messaging/src/email.rs
ERROR T689 and T927 can run in either order but both own app/portals/src/pick_flow.rs / app/portals/src/pick_flow.rs
ERROR T858 and T927 can run in either order but both own app/intake/src/conversation.rs / app/intake/src/conversation.rs
ERROR T862 and T927 can run in either order but both own app/privacy/src/purge.rs / app/privacy/src/purge.rs
ERROR T863 and T927 can run in either order but both own app/portals/src/pick_flow.rs / app/portals/src/pick_flow.rs
ERROR T874 and T927 can run in either order but both own app/intake/src/conversation.rs / app/intake/src/conversation.rs
ERROR T877 and T927 can run in either order but both own app/privacy/src/update_email.rs / app/privacy/src/update_email.rs
ERROR T899 and T927 can run in either order but both own app/intake/src/conversation.rs / app/intake/src/conversation.rs
ERROR T906 and T927 can run in either order but both own app/intake/src/conversation.rs / app/intake/src/conversation.rs
ERROR T927 (vault-job-contact-capture): Phase 1 task must finish before the account checkpoint
ERROR T928 (vault-bound-contact-release): Phase 1 task must finish before the account checkpoint
Tasks: 868
By type: audit 7, build 540, cleanup 9, docs 35, gate 8, harness 269
By stage: 0.5 1, 1 11, 2 80, 3 29, 4 237, 5 432, 6 75, 7 2, checkpoint 1
By model: None 8, claude-opus-5-5 766, claude-sonnet-5-5 94
Opus reviewer: 855
Requirements in docs/spec: 736
Test-design entries: 717
Errors: 100
Exit code: 1
```
