# PLAN-8N — policy questions for Fable / overseer

**Not rulings.** Resolve before applying the marked portions or claiming affected tasks. D-6335 is a temporary number; reserve the actual number and replace consistently. Unmarked vectors are mandatory regardless of these choices. No new task is proposed by this package.

## Q1 — N02 / T896: scope of payment-timer fencing
Evidence: `docs/handoff/drafts/T896.md:55`; `docs/handoff/drafts/TESTS-3/money_review_edges.rs.txt:440–462`; `app/payments/src/charge_rebuild.rs:42–48`. D-6040 explicitly leaves Retime unchanged; pause/retime are not serialized by the intent lock. A writer can commit after the relevant final read.

- A: retain D-6040's fresh-read checkpoint; explicitly record the post-read residual, retain every money test and require the actual lock-wait proof. This is not full race safety.
- B: require linearizability against pause/retime writers, including a deterministic post-read race for each. This needs a separately reviewed participating-writer design, lock ordering, ownership and potentially a budget amendment; cannot establish it with the current acceptance alone.

**Recommend A for this bounded amendment**, with explicit overseer acknowledgement of the unresolved money risk; if the residual is unacceptable, select B and block claim pending design. Never acquire attempt locks under intent or loosen existing money proofs. Do not represent A as resolving the residual.

## Q2 — N04 / T930: targeted event email versus Account purpose
Evidence: `app/businesses/src/account_emails.rs:138–159` genuinely selects owner Account; `app/businesses/src/notice_emails.rs:9–17` specifies targeted sample/backup notices, old address and owner fallback notices. `app/businesses/src/team.rs:222–230` Account is owner-main only. A blanket Account mapping would change producer contracts.

- A: map genuine role/Account templates by actual producer; preserve existing targeted/owner-fallback event exceptions or unmapped membership where a single purpose would contradict their producer contract. No expanded recipient scope. Require explicit inventory and tests, including old address and actual fallback. Escalate any irreconcilable mixed-use ID.
- B: redesign targeted event admission to revalidate every producer-specific recipient condition at delivery, beyond C05's stated role mapping; require separate scope/design and tests, not a blanket Account classification.

**Recommend A** for T930. Known pick/money rows must never escape role checks by being marked targeted. If a producer cannot be classified consistently, stop for a specific ruling rather than inventing an exception.

## Q3 — N07/N09 / T932: PIN turns versus authorized read-back
Evidence: `docs/spec/calls.md:9,17,29`; `docs/decisions.md:3188`; `app/server/src/inbound_voice.rs:80–111,198–217`; `tests/integration/tests/pin_routing.rs:242–250,265–290`. Signed Try and Confirm are distinct. CALL-005 permits an authorized read-back after two bad PINs; CALL-013 requires a spoken prompt repeated once.

- A: treat signed Try as PIN-required, count wrong and missing once, no direct Dial for either. Permit CALL-005 read-back only on an eligible second counted Try with entered bad PIN; missing uses one relay-safe repeated prompt if caps allow, then hangs up on repeated absence. Signed Confirm is a separate authorized action, never a PIN shortcut, and can connect only the recorded eligible line consistent with the parent binding. Keep day/call caps and alert.
- B: count missing as bad for read-back eligibility too (may disclose on a timeout); or remove the read-back exception altogether. Either changes the existing CALL-005/CALL-013 interaction and requires explicit spec reconciliation, not a worker interpretation.

**Recommend A.** Specifically confirm mixed missing/entered-bad sequences: the second counted Try with entered bad PIN may use CALL-005 if all other eligibility checks hold; missing never itself triggers read-back. No cap bypass; no new disclosure to an unlinked/non-A or wrong bound line. This mixed-sequence interpretation is a proposed choice, not existing settled policy.

## Q4 — N08 / T932: early parent reservation versus call-start semantics
Evidence: `docs/handoff/drafts/T932.md:24–33,67–71`; `app/calls/src/handlers.rs:180–230` joins the first stored start to dialed leg, relevant to FEE-022; the draft proposes inserting before contact read, potentially recording a start when no Dial follows.

- A: preserve actual start semantics and enforce parent-specific synchronization before contact access, including competing read-back/confirm, with no false start on pre-Dial failure. No vault read in a transaction. If owned code cannot meet both invariants, stop for minimal design/ownership amendment.
- B: redefine early reservation as call_start (or introduce a separate reservation state). Requires explicit fee/start semantics review, retry and failure policy, and potentially schema/ownership amendment. Do not treat failed preparation as an actual bridge by default.

**Recommend A.** Privacy proof is mandatory under either option; C04 does not authorize cross-line disclosure.

N10 is **not** a new policy question: D-6295 already explicitly accepts the inclusive five-second grace and skew residual (`docs/decisions.md:3188`). Carry it into acceptance and do not change its size. N01/N03/N05/N06/N09 proof additions need no other ruling; T749 stays unchanged.
