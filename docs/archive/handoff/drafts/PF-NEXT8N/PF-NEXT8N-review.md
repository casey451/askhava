# PF-NEXT8N — independent pre-flight plan-gap review

**Base:** supplied main snapshot `eae37c2` (README_REVIEW_BRIEF.md:22). **Method:** static inspection of the eight task entries, prompts, pre-claim implementation drafts, ahead-written regression files, relevant production paths, existing test contracts and decision entries; computed transitive task dependencies. No repository edits, external sources, Rust compilation, PostgreSQL, pytest, Playwright, CI or coverage runs. Existing run reports are supplied evidence, not new results. `OK` means no blocking gap demonstrated in the inspected paths, not a green hand-in or exhaustive audit of the repository. `GAP` includes missing mandatory proof in an otherwise feasible owned path.

## 1. Disposition

| Task | Disposition |
|---|---|
| T749 | OK — repeat reference scan and retain unrelated regression gate |
| T876 | GAP N01 |
| T896 | GAP N02 — scope ruling, not a proven ownership failure |
| T897 | GAP N03 |
| T930 | GAP N04, N05 |
| T931 | GAP N06 |
| T932 | GAP N07, N08, N09 |
| T933 | GAP N10 — acceptance wording only |

## 2. Findings

### N01 | T876 | Kind 4 — stored preference versus later request choice is not exercised

**Evidence:** `kit/prompts/T876.md:9,11` requires an earlier Email then later SKIP, and earlier Both then later Text, to send. `docs/handoff/drafts/TESTS-14/cards_out_email.rs.txt:290–351` constructs a verified web request and ZIP, but not a later 11a choice; `:429–455` directly sets the contact channel and runs the cards worker. `docs/handoff/drafts/T876.md:61–64` lists the two historical-choice cases as missing checks. The allowed shared keys and API exports are explicit in `kit/prompts/T876.md:50`; the existing helper `app/messaging/src/update_emails.rs:195–230` accepts an explicit link and adds the address row to the subject.

**Why it fails:** both positive tests can pass with an implementation that incorrectly reads this request's choice instead of the durable preference whenever a choice is present. They establish channel eligibility but not the required precedence. They also do not prove a distinct update-address versus pick-shared address at send time; `app/messaging/src/email.rs:777–792` is the actual send-time discriminator. The implementation is feasible in owned paths; neither the additional template keys nor their export is an ownership gap.

**Smallest plan change:** require the two actual conflicting-choice cases in the owned `cards_out_email.rs` (use the landed T878/T860 APIs/fixtures after claim); assert durable preference and one update email, correct address-row subject and no homeowner SMS. Include different update and pick-shared addresses if exercising the drain, or explicitly retain the existing prefix resolver proof separately. Keep the rollback, bounce, confirmed/unconfirmed, SMS and replay cases and the unchanged three-template list. **Policy ruling:** no.

### N02 | T896 | Kind 5 — fresh-read guarantee is narrower than a fully fenced timer end

**Evidence:** `kit/prompts/T896.md:9,11` prescribes intent lock plus later reads, explicitly leaves Retime unchanged. `app/payments/src/handlers.rs:534–556` retimes directly via pay_timer; `:561–575` reads due without a row lock; `:585–615` locks and changes pay_timer independently of the intent row. `docs/handoff/drafts/TESTS-3/money_review_edges.rs.txt:440–462` commits a retime before releasing the held intent lock. `docs/handoff/drafts/T896.md:55` identifies the remaining after-read window.

**Why it fails:** the prescribed end-side revalidation can correctly catch all the supplied during-Stripe changes and the before-lock-release race, yet a pause or retime writer can still change its state after the relevant final read. An intent lock does not itself serialize those writers. This is not a claim that the specified tests fail after the prescribed fix, nor a reason to edit unrelated money paths without a ruling. A literal D-6040 implementation remains feasible.

**Smallest plan change:** record explicitly that this is a fresh revalidation at the stated checkpoint, not full linearizability, and pin the demonstrated before-lock-release case. If the policy instead requires no stale end after *any* concurrent pause/retime, authorize a separate participating-writer lock/CAS design with consistent lock order and a deterministic post-read race proof. Never take an attempt-row lock under intent lock simply to make the test pass. Preserve 95% changed-line branch coverage and both Opus rounds. **Policy ruling:** yes, scope of residual money race.

### N03 | T897 | Kind 4 — F11 same-second ordering proof missing from the ahead tests

**Evidence:** `kit/prompts/T897.md:9,11` requires flooring sub-second transcript timestamps and ordering same-second entries by reflog order. `docs/handoff/drafts/TESTS-5/test_runner_quiet_commit.py.txt:32–42` constructs dated commits, `:45–62` permits a custom timestamp, `:102–110` tests only integer offsets including zero, and `:120–131` creates the intervening commit two seconds earlier. `docs/handoff/drafts/TESTS-5/TESTS-5-HANDOFF.md:64` notes same-second ambiguity. `docs/decisions.md:3101` contains F11.

**Why it fails:** an implementation comparing the original fractional instant against the second-resolution Git timestamp can pass the integer-zero case yet reject a valid same-second call. An implementation sorting tied entries by SHA or subject rather than reflog position can likewise pass the separated-commit test. The draft's 28 pass/4 fail report is not evidence for these absent vectors (`TESTS-5/run-results-on-main.txt:2`, under `docs/handoff/drafts/`).

**Smallest plan change:** add tests in the owned `tests/test_runner_quiet_commit.py` using `evidence(timestamp=...)` with a fractional instant in the reflog second; construct two real commits with the same committer/reflog second, prove correct first-commit selection and refusal when another entry intervenes. Use distinct content and subjects to avoid accidental identical SHAs. Retain reviewer overlap, error-result, duplicate-subject and plain proof cases. **Policy ruling:** no; F11 already rules this.

### N04 | T930 | Kind 5 — exact template-to-purpose classification needs producer contract proof

**Evidence:** `kit/prompts/T930.md:9,11` requires mapped purpose checks, with fallback for unmapped rows. `app/businesses/src/team.rs:222–230,759–769` limits Account to owner main; `app/businesses/src/backup_address.rs:315–345` includes verified backups only for other purposes. `app/businesses/src/account_emails.rs:138–159` really uses Account for owner-only messages. `app/server/src/email_due.rs:32–41,66–85` retains owner-inbox and old-address exceptions; `:125–148` resolves receipt pick subjects separately. `docs/handoff/drafts/T930.md:31` explicitly leaves enumeration and targeted/security notice classification to claim. `docs/handoff/drafts/TESTS-19/left_business_notice_gates.rs.txt:132–170,230–261` covers representative mapped rows and owner/backup welcome, not a producer inventory.

**Why it fails:** merely mapping the two tested role templates lets other known pick/money templates fall through the old permissive membership gate, defeating C05. Conversely, treating all `business_*` messages as Account risks dropping targeted member notices. The tests do not establish complete map coverage or preservation of the old-address exception. Account-purpose notices are owner-only, not every main mailbox; distinguish targeted messages from true Account-purpose notices.

**Smallest plan change:** add a checked, explicit producer-derived template/purpose list in the owned `email_due.rs` and a table-driven proof covering each mapped template (including receipt pick-subject resolution and release/close notices), with explicit exception tests for `business_address_changed`, owner inbox and unmapped/targeted notices. Use actual producer strings, not prefix guesses. Do not alter producers or expand mail recipient scope. Escalate only a genuinely ambiguous classification for a ruling. **Policy ruling:** no for producer-mapped templates; yes only if an actual producer contract cannot be classified.

### N05 | T930 | Kind 4 — business text regression does not prove the other send gates remain intact

**Evidence:** `app/businesses/src/consent.rs:304–327` requires current member, phone number version and text consent, with suppression after STOP. `app/messaging/src/business_notices.rs:423–449` uses the same gate at notice fan-out and converts refused texts to email fallback. `app/messaging/src/outbox_sender.rs:353–378` checks owner pause, Arizona hold, current gate, then the phone and area window. `docs/handoff/drafts/TESTS-19/left_business_notice_gates.rs.txt:500–546` queues two consented businesses, uses a noon send, leaves one business and checks one provider call/read. `app/server/src/email_due.rs:115–122` already excludes removed businesses from the email drain.

**Why it fails:** the supplied C07 test proves the new removed-business condition but could also pass after replacing the existing consent predicate with a simple business status check. It does not exercise the earlier notice task's fallback or verify that an active opt-out, stale phone-version consent, and quiet-hours hold remain distinct from a left-business expiry. These are proof gaps, not observed defects in the unchanged sender.

**Smallest plan change:** keep the existing join/version predicates and add only business status; add active unconsented, stale-version, opted-out and quiet-hour controls (or require named unchanged existing proofs for those exact vectors). Add a queued business-notice-after-leave case through the two drains, proving no delivered email fallback or SMS and no disallowed contact read; do not assert that zero internal fallback rows exist if the existing design queues then drops them. No changes to messaging transport, exemptions, STOP or quiet-hours policy. **Policy ruling:** no.

### N06 | T931 | Kind 4 — sign-in/leave race proof does not force the final admission interleaving

**Evidence:** `kit/prompts/T931.md:9,11` requires that a leave racing sign-in never leaves a working session. `app/portals/src/business_auth.rs:1166–1204` uses the link and starts a session in one transaction; `:642–672` has the separate signed-notice link admission path. `docs/handoff/drafts/T931.md:24–35,67–70` proposes a business row lock and calls out signed-notice and direct sender tests. `docs/handoff/drafts/TESTS-19/left_business_sign_in.rs.txt:509–549` checks leave during Verify and exchange then leave, not a forced competing transaction inside final admission.

**Why it fails:** a plain status read at final admission can satisfy a leave that completed before Verify returns and an exchange that completed before leave starts, yet fail to serialize a leave that interleaves between the status check and session insert. Checking every principal independently is still essential; it makes an orphaned session unusable but does not prove the proposed admission fence or no post-leave issuance. The signed-notice admission route must use the same status rule, not only the ordinary mailbox form.

**Smallest plan change:** add a deterministic separate-connection row-lock/barrier vector at the final exchange boundary and a signed-notice POST after leave, including shared active mailbox control. Verify no working principal and the intended session-row result; distinguish session admission from provider delivery already in flight. Preserve member and device checks, generic responses, and use a lock order compatible with the leave transaction if enforcing no orphan rows. No demonstrated need to edit `models.rs`; existing link helpers and owned API can be used. **Policy ruling:** no for working-session guarantee; only if demanding an additional no-in-flight-mail guarantee beyond the plan.

### N07 | T932 | Kind 5 — clarify interaction of required PIN and the existing authorized read-back exception

**Evidence:** `kit/prompts/T932.md:9` and `docs/decisions.md:3188` say wrong or missing signed try digits always take the wrong-PIN path and a PIN turn connects only the matching line. `docs/spec/calls.md:9,17,29` requires authorized read-back after two bad PINs on an A-attested linked call, explicit confirmation, one repeated PIN prompt for no digits, and attempt limits. `app/calls/src/routing.rs:185–200` returns ReadBack at the second bad try; `app/calls/src/pins.rs:510–545` permits the signed confirm of the read-back line; `app/server/src/inbound_voice.rs:80–111,198–217` distinguishes Try and Confirm even though both have nonzero number. `tests/integration/tests/pin_routing.rs:242–250,265–290` pins read-back eligibility. `docs/handoff/drafts/T932.md:8–12` says to keep read-back where consistent with binding.

**Why it fails:** the absolute wording can be interpreted to disable the established read-back/confirm exception or to return ReadBack for a missing digit where the relay rule expects a repeated prompt. The signed Confirm turn deliberately is not a PIN turn. Removing the exception would conflict with CALL-005 and existing tests; allowing a read-back from a different line after parent binding violates C02. The existing test files cannot be edited by T932 to resolve a policy ambiguity.

**Smallest plan change:** rule explicitly that `try>=1` refers to signed Try callbacks, not signed Confirm; retain CALL-005 for eligible entered bad PINs and same-bound-line confirmation only, and specify the missing-digit retry/read-back behavior consistent with CALL-013 and the day/call caps. Require tests for the second bad/missing try, attestation, read-back replay, confirmation and mismatched bound line. Keep public CallTurn and route_with signatures; use a private helper so existing literal callers need no edits. **Policy ruling:** yes, clarify D-6295 against existing CALL-005/CALL-013.

### N08 | T932 | Kind 4 — parent binding proof lacks competing first-connect and bound read-back vectors

**Evidence:** `docs/handoff/drafts/TESTS-CALLS/call_turn_binding.rs.txt:229–275` tests sequential replay and `:379–425` a signed try-0 replay then wrong try-1. `app/calls/src/models.rs:290–320` exposes conflict-safe insert and lookup; `app/calls/src/pins.rs:263–282,438–453` can read back before the connect path; `:510–545` separately confirms. `docs/handoff/drafts/T932.md:11–12,24–33,67–71` explicitly calls for a claim before the first BridgeCall read and a simultaneous A/B test.

**Why it fails:** checking the existing binding and then separately reading contact before attempting the unique insert still permits two simultaneous callbacks to read different contacts for one parent SID. Sequential replay tests will pass. Also, guarding only Dial will not guard the read-back path. The C04 accepted in-flight close residual is unrelated to cross-line disclosure.

**Smallest plan change:** require a deterministic concurrent first-connect proof, with different candidate lines and same fake parent SID, asserting one durable binding and zero losing-contact audit reads, plus a bound read-back/confirm replay test. Ensure authorization and conflict resolution precede contact reads on all paths; if using the draft's early binding, explicitly handle failures before Dial (call_start is used as a start-time record: `app/calls/src/handlers.rs:180–230`). Do not silently redefine a failed/prepared call as a completed bridge; keep the first real start timestamp semantics or document the authorized residual. The vault read must remain outside a transaction (`app/calls/src/pins.rs:254–258`); a separate synchronization seam needs authorization only if the owned implementation cannot meet both contracts. **Policy ruling:** no for the privacy proof; yes if early reservation changes the money-relevant start semantics.

### N09 | T932 | Kind 4 — missing digits are not proven to consume an attempt

**Evidence:** `kit/prompts/T932.md:9` requires counting missing as well as wrong digits. `docs/handoff/drafts/TESTS-CALLS/call_turn_binding.rs.txt:278–334` checks prompt/no Dial/no read/no start for wrong or missing, but never the attempt row in those cases. `:421–425` checks a wrong-digit record in the separate try-0 replay pin. `app/calls/src/pins.rs:313–340` presently skips missing digits entirely; `:352–378` implements the per-SID/try idempotent counting seam.

**Why it fails:** rejecting missing digits but returning AskPin without recording them passes the new missing-digit test. A webhook replay may also double-count if only the entered-digit branch keeps the prior-record lookup. Both violate the new rule even with the correct no-Dial result.

**Smallest plan change:** in the owned test, verify `calls.pin_call` and the daily count for missing and wrong tries; replay identical signed callbacks and assert one increment per try, no extra readback or bridge, and cap behavior per N07. No new table or server route needed. **Policy ruling:** no, subject to the exact read-back outcome clarified in N07.

### N10 | T933 | Kind 5 — broad generation acceptance omits the expressly accepted five-second residual

**Evidence:** `kit/prompts/T933.md:9,11` requires both a stale close to leave replacement B open and an inclusive `queued_at + 5 s` bound; `docs/decisions.md:3188` explicitly accepts replacement inside the grace and clock skew residuals. `docs/handoff/drafts/TESTS-CALLS/line_close_generation.rs.txt:353–416,421–499` covers delayed replacement, equality/+5/+6, legacy, malformed and null payload cases. `tests/integration/tests/line_close_paths.rs:210–220,340–373,400–418,520–546` supplies coherent injected clocks and checks row counts/dedupe rather than exact payload equality. `app/calls/src/lifecycle.rs:132–158,184–200` ties the notice to the returned closed line.

**Why it fails:** taken literally, “a close queued for line A ... leaves B open” is impossible for a replacement assigned inside the accepted grace. The later D-6295 ruling resolves policy; the acceptance should carry its boundary so a worker does not invent a line-ID cross-layer lookup or accidentally reject the +5-second case. No actual missing ownership is demonstrated, and the existing line-close tests appear compatible. The cancellation notice is queued via existing business notices, not a direct send.

**Smallest plan change:** qualify the stale-replacement case as B assigned strictly later than `queued_at + 5 s`; explicitly pin a replacement within grace as accepted residual, plus no notice when no row closes. Keep legacy absent-key behavior but fail closed on explicit null, wrong type, parse error or cutoff overflow. A `pub(crate)` helper in owned lifecycle called from owned close_tasks satisfies the private-within-crate seam; no jobs↔calls dependency. **Policy ruling:** no; apply the existing D-6295 ruling, not a new tolerance.

## 3. Order of intervention

1. **Before claim, overseer/Fable:** N07 (PIN/read-back policy) and the money-race scope N02. N08 requires deciding whether early binding changes start-time semantics before choosing that implementation. Do not weaken money or privacy controls to satisfy tests.
2. **Repair acceptance/test pointers before the individual claims:** N01 (T876); N03 (T897); N04–N05 (T930); N06 (T931); N08–N09 (T932); N10 (T933). These can be repaired predominantly in owned tests or prompt/decision text through the overseer. No broad ownership expansion is justified by this review.
3. **Claim order:** the task dependency graph contains T932 directly in T933's deps; do not claim them in parallel (`kit/prompts/T932.md:9`, `kit/prompts/T933.md:9`). T876 has T860 and T878 directly; recheck their landed interfaces, not just draft fixture APIs. T930 and T931 are independent of one another in the supplied graph; both directly depend on T734. T931 also directly depends on T925. T749 may proceed after its required predecessors and a fresh reference scan.

### Additional checks / limitations

- T749: the reference scan under app/tests/scripts found only `app/messaging/templates/en.json:132` and `app/messaging/templates/es.json:165`; the previous unrelated quote regression is conditional, not a demonstrated blocker (`docs/handoff/drafts/T749.md:23–34`). Keep all existing template and unrelated regression gates unchanged. No new test run.
- Budget: D-6239 (`docs/decisions.md:3165`) globally exempts unchanged copied ahead tests, even where not repeated in acceptance. All new product, test corrections and documentation lines count. No numerical overrun demonstrated; estimates in the implementation drafts are not measured diffs. Shared API exports, owned template keys, metadata and documentation are explicitly allowed by the shared-path provision (e.g. `kit/prompts/T876.md:50`); protected files remain protected. T897 is the designated harness task.
- Consent and privacy: the existing business notice and SMS gates must remain authoritative (N05); T931 sign-in is not permission to send marketing or bypass consent. T932 is an inbound signed masked-line bridge, not an outbound safety/marketing call; retain signed callback verification, authorization, attempt limits and audit controls. T933 must reuse the queued notice path and not introduce a direct outbound call/text. No runtime consent, suppression or quiet-hour validation claimed.
- Dependencies: transitive closures computed from `kit/tasks.json`: T749 231, T876 617, T896 531, T897 388, T930 539, T931 562, T932 546, T933 547 distinct predecessors. These counts establish graph reachability only, not whether every dependency has landed. No missing hard dependency or unowned edit proved from inspected paths. Re-evaluate exact landed APIs on claim. Existing baseline reports are not fresh compilation proof; a full line-by-line read of the entire repository and every transitive dependency was not performed.
