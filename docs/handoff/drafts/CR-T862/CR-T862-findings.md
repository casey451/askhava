# CR-T862 — Laftly adversarial static review

**Verdict: FAIL — targeted remediation and regression verification before merge.** Snapshot: supplied `CR-T862.zip`, branch head and `T862.diff`. The D-6292 whole-message parser itself passes the adversarial grammar traces below; I did not find an explicit quoted, forwarded or third-party message with its framing intact that it accepts. The principal remaining problem is the lifecycle of the new row, not another blacklist omission. Do not reopen the three earlier parser designs.

| Critical | High | Medium | Low |
|---:|---:|---:|---:|
| 0 | 1 | 2 | 0 |

Severity is reviewer-assigned. All paths relative to `repo/`. Results are static traces, not executed Rust or PostgreSQL tests. No application files changed.

## Findings

### E01 | HIGH | PRIV-007, PRIV-011, PICK-029 | An in-flight capture can recreate the address after deletion

- **Requirement:** `docs/spec/privacy.md:11,15`; `kit/prompts/T862.md:11`: the new address must be purged with the contact. The retained phone is not a reason to retain the old email.
- **Evidence:** `app/privacy/src/scrub_context.rs:47–67` reads the contact and performs scrub/name work before capture. `app/privacy/src/vault.rs:651–667,679–690` reads the contact without a row lock. `app/privacy/src/conversation_email.rs:211–245` reads the existing email and upserts by contact ID, without checking a deletion generation or joining the retention lock protocol. `app/privacy/src/purge.rs:398–431,441–448` nulls contact fields and deletes the email row; `:461–479` uses that operation for Delete my data. `migrations/0218_privacy_conversation_email.sql:15–22` permits a new row as long as the retained contact ID exists. The automatic purge takes the retention and homeowner locks (`app/intake/src/purge.rs:225–242`), but the new capture is earlier than intake (`app/server/src/inbound_text.rs:593–627`), and web chat has a separate scrub transaction (`app/server/src/chat_codes.rs:128–136,160–181`). Neither `keep` nor `capture` takes those locks.
- **Failing input/interleaving:** Contact Zelda has no conversation-email row. A previously received message `my email is zelda@example.invalid` begins processing on connection A; pause after the contact was read, before the new email INSERT. On connection B run and commit Delete my data (or an otherwise eligible retention purge). Resume A. The contact still exists, the foreign key permits INSERT, and the old message can create a new address and stored audit after the deletion committed. No new post-deletion message is needed. The new pick-code reader can subsequently return the recreated address. The same problem applies to a pending update-choice store unless its caller establishes a suitable lifecycle guard. This is an interleaving demonstrated by source, not an observed production incident.
- **Smallest fix:** make capture and purge share a contact lifecycle fence. At minimum serialize the new write with the purge in a consistent lock order and ensure a write that started before a deletion cannot proceed on a stale contact generation after the deletion. A mere FK, or a lock only around the final INSERT, does not provide the latter guarantee. Reuse the intake/homeowner retention protocol where possible; if a deletion marker or generation requires files outside T862 ownership, file a narrow plan gap. Preserve the ability to collect newly supplied contact data in a legitimately authorized new conversation; do not permanently blacklist a phone. Avoid locking the contact after a read-counter lock if another route takes those in reverse order.
- **Regression vector:** two connections and a deterministic barrier after A reads contact but before A writes email; B deletes, then A resumes. Require either A commits before B (and B deletes the row), or A observes stale generation and does not recreate it. After both commit, both readers return None and no old address exists. Run with phone-only contact (purge UPDATE may affect zero rows), with an existing email and with no email; repeat through scheduled retention and manual delete. A genuinely new authorized message is a separate positive control. Do not use sleeps as proof of ordering.

### E02 | MEDIUM | INT-050, PICK-029, PRIV-001, D-5997 | Bare update-choice entry point silently strips a display name

- **Requirement:** `docs/spec/intake.md:54` says only one well-formed email address; `kit/prompts/T862.md:9,11` and `docs/decisions.md:3202` describe a bare update-choice address, not a reported or third-party address. D-5997 also explicitly requires the copied `UpdateAddress::parse` shape check; that creates a contract tension rather than a reason to silently expand the conversation grammar.
- **Evidence:** `app/privacy/src/conversation_email.rs:189–199` calls `shaped(typed)` directly, unlike `:89–105` which checks the original ASCII token and equality with its normalized address. `:153–160` calls `bare_address`. `app/privacy/src/business_contacts.rs:139–157` strips any prefix before `<` if the rest ends in `>` and the inner string is nonempty. `app/privacy/src/update_email.rs:51–58` has the same shape; the copy is deliberate. There is no requirement that the prefix be a display name, nor that it be the homeowner's name.
- **Failing input:** update-choice API receives `My contractor's email is <contractor@example.invalid>`; the helper extracts `contractor@example.invalid`, passes the nonempty name/dotted-domain checks, returns true and stores it for Zelda. `Zelda <contractor@example.invalid>` and `contractor@example.invalid <other@example.invalid>` also pass; the latter contains two literal addresses before stripping. Ordinary cued capture correctly refuses these forms. This is a demonstrated API behavior; the later T892/T878 caller is not present in this snapshot, so actual route reachability is not established. The finding concerns the bare-answer boundary, not a D-6292 cued-parser bypass.
- **Smallest fix:** reconcile the bare-only requirement with the explicitly copied shape check. Preserve that check, but first require the trimmed input to be a single literal address with exactly one `@` and no display-name wrapper or surrounding prose; use the same validator in the future caller so validation and storage agree. If the owner intends mailbox display-name syntax at this step, obtain an explicit ruling and classify this as an accepted policy choice rather than a defect. Do not alter business mailbox parsing globally.
- **Regression vector:** call `keep_conversation_address` with each of the three examples above on a fresh contact and on one with `zelda@example.invalid` already stored. Require false, no changed row ID and no capture audit; positive control `  Zelda@Example.Invalid  ` returns true and stores the lowercase address. Add a served INT-050 test once T892/T878 is integrated, including the case where a malformed reply must close or retry according to the current step.

### E03 | MEDIUM | INT-012, PRIV-003, D-5956 | Concurrent identical stores can write and audit twice

- **Requirement:** `docs/decisions.md:3202` explicitly says same address again writes nothing and adds no audit row; `kit/prompts/T862.md:9,11` requires stored once. `app/privacy/src/conversation_email.rs:202–204` documents the same contract.
- **Evidence:** `app/privacy/src/conversation_email.rs:211–226` performs a nonlocking SELECT and equality check; `:227–245` generates a fresh row ID, seals and uses an unconditional ON CONFLICT UPDATE, followed by a stored audit. `:189–199` exposes that routine through the bare update-choice API. `migrations/0218_privacy_conversation_email.sql:15–19` prevents two physical rows, not two writes or audits. The messaging read counter (`app/privacy/src/vault.rs:727–739`) may serialize ordinary capture calls in the same hour, but is not used by the bare writer before its SELECT and cannot serve as a general per-contact lock.
- **Failing input/interleaving:** two independent transactions call `keep_conversation_address` for Zelda with `zelda@example.invalid`. Both see no row (or both see a different old address). A inserts and commits; B's upsert then updates the same unique contact row with a fresh ID and creates another audit. Final row count is one, but two stores are recorded and the first row ID was needlessly replaced. No actual caller concurrency was tested; the public API does not enforce serialization and its future caller is absent.
- **Smallest fix:** serialize per-contact writers before the equality check, using the lifecycle fence from E01. A lock on the email row alone is insufficient when there is no row. Recheck equality inside the fence and skip writes and audit for a match. Preserve atomicity and caller transaction rollback.
- **Regression vector:** independently start two bare-writer transactions; pause both after the pre-write observation (on fixed code the second should wait before that observation). Finish both. Assert one row, one stored audit, and the first committed row ID survives. Repeat when replacing an old address with the same new value; expect exactly one additional stored audit. Sequential and genuinely different addresses are controls.

## Adversarial input ledger

The following cases were manually traced against the supplied implementation. No claim of executable test results. Unless stated otherwise they use ordinary `typed_address`/`read_inbound_for`, not the update-choice helper. `A` = `app/privacy/src/conversation_email.rs:89–105` (whole grammar and @ count); `P` = `:109–133` (tokens and punctuation); `F` = `:137–149` (fold); `S` = `:153–160` plus `app/privacy/src/business_contacts.rs:139–157` (shape); `K` = `:189–245` (bare entry/store). `None` means no capture row or capture audit, existing value left alone, not that the existing inbound read audit is absent. Backslash escapes in the input column denote the actual character, not literal backslash text. All addresses fictional.

| Input | Expected under governing rule | Code result (traced) | ID |
|---|---|---|---|
| `my email is zelda@example.invalid` | Store | Accept A,S | OK |
| ` Hello! My Email Address Is Zelda@Example.Invalid. Thank you! ` | Store lowercase | Accept P,F,S | OK |
| `Buenos días, mi correo electrónico es: zelda@example.invalid gracias!` | Store | Accept P,F,S | OK |
| `hi\nmy email is\tzelda@example.invalid\nthanks.` | Store | Accept P,A | OK |
| `"my email is contractor@example.invalid"` | Refuse | Cue/address quote prevents match A,P | OK |
| `"Hello,\nmy email is contractor@example.invalid\nThanks"` | Refuse | Opening quote prevents greeting/cue A | OK |
| `The shop said:\n"my email is contractor@example.invalid` | Refuse | Leading prose A | OK |
| `my email is contractor@example.invalid"` | Refuse | Nonplain address A | OK |
| `He said: '"my email is contractor@example.invalid"'` | Refuse | Leading prose A | OK |
| `El taller dijo:\n“mi correo es taller@example.invalid”` | Refuse | Leading prose A | OK |
| `Joe: my email is contractor@example.invalid` | Refuse | Leading name A | OK |
| `Fwd: my email is contractor@example.invalid` | Refuse | Leading token A | OK |
| `FW:\nmy email is contractor@example.invalid` | Refuse | Leading token A | OK |
| `RE: my email is contractor@example.invalid` | Refuse | Leading token A | OK |
| `RV: mi correo es taller@example.invalid` | Refuse | Leading token A | OK |
| `> my email is contractor@example.invalid` | Refuse | Leading marker A | OK |
| `Hi,\n> my email is contractor@example.invalid` | Refuse | Marker before cue A | OK |
| `my wife's email is wife@example.invalid` | Refuse | Wrong cue A | OK |
| `my landlord's email is landlord@example.invalid` | Refuse | Wrong cue A | OK |
| `el correo de mi hijo es hijo@example.invalid` | Refuse | Wrong cue A | OK |
| `mi correo es el de mi hijo hijo@example.invalid` | Refuse | Wrong token/trailing words A,S | OK |
| `send it to my contractor at contractor@example.invalid` | Refuse | Wrong cue A | OK |
| `not my email is contractor@example.invalid` | Refuse | Leading negation A | OK |
| `my email is not contractor@example.invalid` | Refuse | Wrong token A,S | OK |
| `my email is contractor@example.invalid not mine` | Refuse | Trailing text A | OK |
| `actually use zelda@example.invalid` | Refuse | No allowed cue A | OK |
| `sorry, my email is: zelda@example.invalid` | Refuse (explicit reversal) | Leading apology A | OK |
| `my email is zelda@example.invalid or other@example.invalid` | Refuse | Two @ A | OK |
| `my email is zelda@example.invalid zelda@example.invalid` | Refuse (explicit reversal) | Two @ A | OK |
| `my email is zelda@example.invalid or other at example dot invalid` | Refuse | Trailing text A | OK |
| `my email is zelda@example.invalid other(at)example(dot)invalid` | Refuse | Trailing text A | OK |
| `my email is zelda at example dot invalid` | Refuse | Zero @ A | OK |
| `my email is zelda @ example.invalid` | Refuse | First address token lacks @ A,S | OK |
| `my email is zelda@ example.invalid` | Refuse | Empty domain/trailing tokens A,S | OK |
| `my email is zelda＠example.invalid` (fullwidth @) | Refuse | Zero ASCII @ A | OK |
| `my email is zеlda@example.invalid` (Cyrillic е) | Refuse | Non-ASCII address A | OK |
| `ｍy email is zelda@example.invalid` (fullwidth m) | Refuse | Cue not folded to ASCII F | OK |
| `my\u200b email is zelda@example.invalid` | Refuse | Zero-width cue character A,F | OK |
| `my email is zelda@example.invalid\u200b` | Refuse | Nonplain address A | OK |
| `my email is zelda@example.invalid\r\nthanks` | Refuse | CR remains in address A,P | OK |
| `my\u00a0email is zelda@example.invalid` | Refuse | NBSP not a separator P | OK |
| `mi correo electro\u0301nico es zelda@example.invalid` | Refuse under implementation's listed composed-accent folding; owner clarification if decomposed accents intended | Combining mark survives F | OK / UX note |
| `zelda@example.invalid` | Refuse ordinary message (explicit acceptance) | Missing cue A | OK / UX note |
| `my email: zelda@example.invalid` | Refuse | Missing is A | OK |
| `email me at zelda@example.invalid` | Refuse | No cue A | OK |
| `mi email es zelda@example.invalid` | Refuse | No listed cue A | OK |
| `my email is zelda@example.invalid, thanks` | Refuse (explicit reversal) | Comma after address not accepted A,P | OK |
| `my email is zelda@example.invalid please` | Refuse | Trailing word A | OK |
| `my email is zelda@example.invalid 😊` | Refuse | Trailing token A | OK |
| `"hello" my email is zelda@example.invalid` | Refuse (explicit reversal) | Leading quote A | OK |
| `my email is zelda@example.invalid?` | Refuse | `?` nonplain A | OK |
| `my email is zelda@example.invalid!!` | Refuse | Only one final mark split; remaining ! nonplain A,P | OK |
| `my email is @example.invalid` | Refuse | Empty local S | OK |
| `my email is zelda@example` | Refuse | Domain not dotted S | OK |
| `my email is zelda@example..invalid` | Refuse | Empty domain part S | OK |
| `my email is zelda@-example.invalid` | Accept under copied shape; stricter DNS policy would refuse | Accept A,S; no hyphen placement check | Shape residual |
| `my email is zelda@example.invalid%` | Accept under copied shape; stricter domain policy would refuse | Accept A,S; domain punctuation not restricted beyond common alphabet | Shape residual |
| `my email is zelda..alias@example.invalid` | Accept under copied shape; stricter dot-atom policy would refuse | Accept A,S | Shape residual |
| `my email is ` + 255 ASCII `a` + `@example.invalid` | Refuse over max length | S rejects >254 chars | OK |
| `my email is zelda@example.invalid` + 100,000 ` x` tokens | Refuse; linear work | P allocates token vector, A refuses trailing words | OK / resource note |
| 1,000,000 `x` + `@example.invalid` | Refuse; linear work | P scans token, F may allocate for cue matching, A refuses | OK / resource note |
| 1,000,000 spaces + valid cue | Accept under grammar | A,P scan spaces; no input cap inside parser | OK / resource note |
| `Hello,\nmy email is contractor@example.invalid\nThanks` pasted verbatim from contractor with **no quote or forwarding marker** | Semantically should not store a third party, but indistinguishable from allowed self-report | Accept A,P | Policy residual |
| `my email is contractor@example.invalid` typed by someone who does not own it | Ownership unproven; grammar accepts explicit self-report | Accept A,S | Policy residual |
| Bare update choice: ` Zelda@Example.Invalid ` | Store | Accept K,S | OK |
| Bare update choice: `My contractor's email is <contractor@example.invalid>` | Refuse if bare-only contract applies | Accept K,S, strips prefix | E02 |
| Bare update choice: `Zelda <contractor@example.invalid>` | Refuse if bare-only contract applies | Accept K,S | E02 |
| Bare update choice: `contractor@example.invalid <other@example.invalid>` | Refuse two addresses | Accept K,S, stores other | E02 |
| Bare update choice: `zelda@example.invalid other@example.invalid` | Refuse | S rejects whitespace | OK |
| Bare update choice: `zelda@example.invalid` twice sequentially | One stored audit | K skips identical row | OK |
| Bare update choice: same address in concurrent transactions | One stored audit | Both may pass stale SELECT; two upserts/audits K | E03 |
| Cued message paused before write, delete commits first | No recreated row | K allows upsert against retained contact | E01 |

## Missed own email, ownership and bounded work

- The ordinary message `zelda@example.invalid`, comma before thanks, apologies, corrections without cue, nonlisted Spanish variants, emoji and normal CRLF formatting all refuse. These are the current explicit grammar's consequences, not new defects. The D-6292 prose at `docs/decisions.md:3185` says she can send the address alone, but the actual task acceptance (`kit/prompts/T862.md:11`) explicitly refuses a bare address anywhere except the update-choice entry point. Integration test `tests/integration/tests/conversation_email.rs:188–218` pins refusal. Fix the guidance to say resend using an exact cue or use the update choice. Do not add a general bare-address fallback. Consider an NFC-only word-folding change for decomposed Spanish accents only if the owner wants it; do not normalize the address or strip format controls.
- There is no ownership proof in a syntactic allowlist. A copied message with its context stripped, or a false first-person claim, is textually identical to a legitimate claim. If PICK-029 requires mailbox ownership rather than a self-reported address, verify mailbox control and bind it to the homeowner before treating it as an alternative authorization destination. This is a product/security policy decision, not a further quote-guard fix; do not count the indistinguishable cases as parser defects. T862 does not yet send a pick code.
- The parser is O(n) time and O(n) worst-case auxiliary memory: the @ scan, token splitting/last-character scans, and a constant number of phrase checks are bounded passes; the phrase count and phrase lengths are fixed. `shaped` performs a fixed number of linear scans, including lowercase allocation before the 254-character check (`business_contacts.rs:139–146`). No super-linear input found in the new parser. It allocates a full token vector before refusing excessive tokens and may scan/allocate for a huge first token. Optional hardening: stop after the maximum possible grammar pieces (14), check bounded raw length at the edge if product-approved, and benchmark large tokens and separators. Do not claim a finite raw length is imposed by T862. The existing scrubber/name pipeline is separate and this is not a complexity certification for it.

## Privacy, lifecycle and reader controls

- `conversation_email.rs:69–78,231–245,311–315,339–355`: plaintext wrapped in `SecretString`, stored through sealing, audit subject is opaque row ID and change is field name, read count and audit committed before return. `vault.rs:363` maps DB error to a fixed variant. No added raw-address log statement found. No runtime log capture performed.
- `scrub_context.rs:61–68` returns the original scrub result, not the capture result. `scrub.rs:563–582,828–839,882–891` normalizes and cuts tokens containing an actual @; the valid cued-address examples retain no literal address in scrubbed text. Existing scrub coverage for spaced/spelled/lookalike addresses is not proven by the capture parser refusing them. Add full scrub-output assertions rather than testing absence of `@` alone, since split/spelled addresses may contain no @. Do not count unchanged scrubber issues without a separate verified trace.
- `conversation_email.rs:257–285,298–315` uses fixed grant pairs and own-record ID only from proof; `api.rs:169–178` keeps proof fields private and accessor crate-only. PickCode requests no generic email field; existing phone-only grant is tested at `tests/integration/tests/conversation_email.rs:246–265`. No business, AI or general owner read of the new table was found in the application sources. Production pick-code and export callers are later tasks; cannot establish their end-to-end behavior from this package.
- **Deferred reader-enforcement gap:** `tests/security/tests/vault_readers.rs:18–25,144–153` does not include either new reader. The public pick-code function takes a UUID, so crate restrictions depend on the guard being updated; a planted call outside picks would not be detected by this particular scanner. D-5956 (`docs/decisions.md:3202`) expressly assigns both scanner entries to a follow-up harness task, so not counted as an additional T862 defect. Track before consumers ship; add forbidden call fixtures in quotes, intake and business portal, allowed picks and homeowner portal fixtures, and retain the existing proof compile-fail tests. No current unauthorized caller observed.
- **Deferred encryption/key-rotation limitations:** D-5956 explicitly records the same seal namespace weakness as update_email/stated_name (a ciphertext plus original row ID transplanted together can open) and no re-seal of this table by `rotate_batch`; not counted again. `conversation_email.rs:219–231,311` uses the stated-name seal/open, and `vault.rs:751–755` describes contact rotation. Require rotation coverage before retiring any relevant key. A ciphertext-only swap between different IDs should fail; test it. Do not represent row-ID binding as table/contact binding.
- Sequential purge and cascade are wired (`purge.rs:417–431,441–448,461–479`; migration `:17`); E01 is the missing concurrency guarantee. Confirm direct Delete my data, rollback, double purge, and cascade; no PostgreSQL backups or deployed retention jobs inspected.

## Regression priorities and test coverage

Existing integration tests: `tests/integration/tests/conversation_email.rs:131–167` sequential repeat, replace, scrub, read audit; `:169–183` Spanish; `:188–218` refused messages; `:224–241` bare update entry; `:246–265` page-source separation; `:270–278` sequential purge; `:283–305` proof isolation; `:309–316` in-transaction pick read refusal. Unit grammar tables at `conversation_email.rs:369–455` cover positive controls and many earlier negative examples. None of these demonstrates the E01/E03 concurrent interleavings or E02's display-name normalization.

Additional regression pins (beyond the three findings):

1. Seed existing valid address then run all refused ordinary-message vectors above; assert row ID/ciphertext and stored audit count unchanged, complete scrub text checked, not just absence of `@`.
2. Exercise capture from real signed SMS and authenticated web-chat routes with fictional data, not only `read_inbound_for`; verify no contact email appears in AI request or business/card payload, raw error, captured logs or audit. Business SMS and anonymous web chat are negative controls. Use fake provider adapters only.
3. Test rollback of capture and bare choice with caller transaction, including audit failure; after rollback neither row nor capture audit exists, prior address intact.
4. Direct `delete_my_data`, double purge, row cascade, read failure after ciphertext corruption, own-record reader in an existing transaction, both reader counters/audits and no value in errors. Add a wrong-row ciphertext swap (not the explicitly deferred ID-plus-ciphertext transplant).
5. Generate Cartesian grammar tests across all greetings, cues, thanks, legal separators and punctuation; perturb each boundary with a disallowed mark/word/control. Test 254/255 ASCII-character address boundaries with otherwise valid shape. Add bounded large-input benchmark; do not use wall-clock thresholds in ordinary CI as correctness assertions.

## Scope, exclusions and handoff

- Used only supplied package and its owner rulings; `D-6292` and current acceptance override earlier D-6240 and draft examples. D-6293–D-6297 concern other tasks; no findings reopened there. No external sources. No independently fetched main, compiler, SQLx build, PostgreSQL, provider calls, fuzz runner or production route execution. Rust toolchain not present in the review runtime. Ledger is manually traced; no red/green claims.
- E01 and E03 share a likely fix. E02 needs a narrow policy reconciliation, because the mandated shape copy deliberately supports display-name stripping in its original context. The reader scanner and rotation issues are known follow-ups, not duplicate findings. If the owner expressly accepts E02, remove that finding from the blocker count, but keep regression pins for the chosen behavior.
- **Merge recommendation:** retain D-6292 grammar; require deterministic lifecycle and idempotency regression evidence, and settle bare-answer policy before wiring the future caller. Do not spend another attempt growing a blacklist. The evidence does not establish full launch readiness or real-world mailbox ownership.
