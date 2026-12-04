# VAULT-C rulings (Fable, Nov 30 about 20:45Z; record as a D-6194 follow-up decision in the plan PR that adds C1 to C4)

Source: ChatGPT VAULT-C-PLAN (HOLD, blockers P1 to P9), `VAULT-C-PLAN-review.md` in this folder.

1. **Option B, no other shape.** Capture job-scoped name and address at intake, and a pick-scoped email at `record_contact_choice`. Freeze a release binding. Option A (seal at release) can still copy a later job's values.
2. **P1: extend the existing `ReleaseProof`, not a new capability.**
   - `server` composes the mint (`app/server/src/release_sink.rs`, `release_settled`). The proof carries pick, job, business and generation.
   - `privacy` keeps a local binding table keyed by pick: first writer wins, any mismatch fails closed, and privacy checks the job snapshot itself.
   - IDs only, no cross-schema SQL. The SEC-030 mint scan stays the guard.
   - P9: check the snapshot is complete before the claim. Binding, claim and audit commit in one transaction; plaintext leaves only after commit. Log this against D-1564.
3. **Four ordered tasks, each depending on the last, with no half cutover:**
   - **C1:** privacy snapshot tables, generation, binding registry, purge paths (P8), and the new tables in key rotation.
   - **C2:** capture in intake (name and address) and in picks at `record_contact_choice` (email).
   - **C3:** the proof extension, release sink, picks release and released view (P9). After T925.
   - **C4:** CALL-005 read-back, PICK-042 queue and send (P6), `vault_readers` restrictions, docs, and removing global reads from release paths.
   - **P7** (update_email key rotation) is a separate small task. It blocks the first key retirement, not Gate C.
4. **P4: no backfill, quarantine or refund workflow (no real data exists).** A release with no binding fails closed. The global fields stay for non-release uses only.
5. **Defaults the draft checks against the intake flow:**
   - Each job gets its own immutable copy from the request-scoped capture.
   - A later answer never changes a job that already has a bound release.
   - A pick-shared email lives only in the pick-scoped capture.
   - Contact-wide emails (opt-out, retries) keep the global field. If any of those routes depends on the shared email, the draft flags it rather than deciding.
6. **P3: yes.** D-6194 is the spec change.
   - Each task logs a decision naming every changed test, and keeps or strengthens every authorization, audit, rollback and no-plaintext assertion.
   - Those tests are owned. A protected test goes through a harness task.
7. **Next step:** ChatGPT writes VAULT-C-PLAN-2 as claim-ready records against main *after T925 merges* (including its final code), with every write enumerated (D-6190). The overseer supplies ids and migration numbers (P5). Then one Opus review.
