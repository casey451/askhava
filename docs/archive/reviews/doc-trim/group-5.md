# Documentation trim list, group 5: Crate notes, other crates (from [the list](../doc-trim-fix-list-2026-12-16.md))

## 5. Crate notes, other crates

Patterns that recur below (each file block gives its own lines and counts):
- **P1 cross-reference lines** (`(task NNN) cross-reference (D-3620): the build note of TNNN is in X: grep -n '(task NNN)' X`): about 21 words each; the path is written twice. Shorten to `- [IDS] (task NNN) note in X (D-3620).` Keep the IDs, the task tag, the path and D-3620. All 155 pointers checked: none broken, none points at its own file. Saves about 10 words a line.
- **P2 run commands**: `cargo test -p askhava-integration --test <file>` (or `-p askhava-security --test`, or `-p askhava-<crate>` alone) after a test file's name repeats tests/README.md lines 8-11, which give the command for each test folder. Drop the command when it only runs the named file. Keep commands with a filter (`tests::clock`, `--lib links::tests`) or extra flags.
- **P3 generic (change) lines**: "After changing a query: `sqlx migrate run`, then `cargo sqlx prepare ...`" repeats docs/brains/rust-production.md R8 and docs/brains/postgres-operations.md item 13. The migration recipe is said in full once in app/core/NOTES.md lines 59-60 (core owns migrations). "Run clippy, `cargo fmt --all --check`, `bash scripts/smoke.sh`" repeats the root CLAUDE.md Quality section. Cut these lines in each crate. Keep only a crate-specific first line (for example `-- ops (T###)`) and point to core NOTES lines 59-60.
- **P4 line-1 title**: `# <crate> notes (D-3474): one entry per line, ...; grep by ID, never read whole; add yours at the end, one line each.` (26 words) repeats docs/code-docs.md section 2 and the crate CLAUDE.md `## Detail`. Shorten to `# <crate> notes (D-3474; format: docs/code-docs.md section 2)`. Line 1 is cited nowhere. Saves 14 words a file.
- **P5 `## Detail` paragraph**: the same 66 words in all 14 crate CLAUDE.md files, loaded automatically in every session that touches the crate. Replace with one line: "`app/<crate>/NOTES.md`: one entry per line; grep it by requirement ID, file or word, never read it whole; append yours (`docs/code-docs.md` section 2)." check_code_docs.py needs only the heading. It is the last section, below every cited line. Saves about 45 words a file.
- **P6 (purpose) task histories**: "T### added ..." sentences that repeat the first line of the same task's `**What T### built**` note in the same file. Cut the sentence when that note exists. Otherwise move it to the end as a `(task NNN)` line, keeping its IDs.
- **P7 stale "No caller yet / Not here yet / Not wired yet / until T###" clauses**: each one listed below was checked against the code on aa1607d83. Replace the clause with the current fact or drop it.
- **Pinning**: these files' cited lines are pinned by docs/audits/phase1-audit*.md, which are dated evidence. The pinned lines are quotes NOTES 56, 61, 261; jobs NOTES 55; site NOTES 35; core NOTES 74; ops NOTES 2; and CLAUDE adapters 4, 11; ai 12; businesses 19, 26, 28; catalog 7; jobs 4, 23; licensing 13; ops 4, 12, 16; recovery 4, 10. Under scripts/check_doc_compaction.py, nothing above a pinned line may be added or removed. Two ways to work with this. (a) A plan change with its own decision adds `docs/audits/` to CITE_EXCLUDES, as D-6751 and D-6770 did for the decision log and drafts. (b) Above a pinned line, empty a merged-away line in place: check_code_docs.py accepts blank NOTES lines, and the compaction check passes a blank line. Option (a) frees most of quotes, which is otherwise frozen through line 261.

### `app/businesses/NOTES.md`
Size 14,237 words (about 28,590 tokens at bytes/4). Readers: grep by requirement ID during businesses work. Status: owned by T627 (queued) and also by T626 (queued; its files list app/businesses/NOTES.md), so two queued tasks own this file and the plan should give it to one of them. Already planned: T627 merges 189 task-note lines into rules and owns lines; one fact per entry; budget 93 KB.
1. **Wrong ID tags, lines 30-46 and 65-74:** fix these tags before T627 merges, because T627 merges lines by the IDs they share. Lines 32 and 34-46 carry the complaint IDs `[BIZ-011 BIZ-012 OPS-005 BIZ-029]`, but they describe capability, links, leaving, service area and public names. Lines 65, 67, 69, 70, 72 and 74 carry `[BIZ-004 BIZ-049 LIC-043 CARD-001]`, but they describe the base ZIP, reapply and lift_no_cover. Retag each line with the IDs its text applies, or `-`. Why: a grep for BIZ-011 returns 13 unrelated lines, and T627 would merge by these wrong IDs. Saves 0 words; fixes an inaccuracy.
2. **P1, lines 166-297 (26 lines, 562 words):** shorten each line (for example 166, 173, 203, 209-211). Saves about 280.
3. **P6, purpose lines 2-6 (225 words):** 10 of the 12 tasks named there (T220, T182, T081, T083, T196, T085, T149, T150, T232 and one more) have their own `**What T### built**` line. Cut those sentences. Move T082 and T248 to the end as `(task 082)` and `(task 248)` lines; line 2 and the others stay as one short purpose sentence. Saves about 180.
4. **P2, (tests) lines 134-150 and 155 (28 commands):** drop the `run cargo test -p askhava-integration --test X` commands. Keep `--lib links::tests` (line 138) and the `tests::...` filters (147-149). Saves about 150.
5. **Stale (change) to-dos, lines 118, 124 and 125:**
   - Line 118 says "the complaint intake route calls `record_complaint`". portals/src/business_portal.rs calls it.
   - Line 124 says pass `AccountMailer` in `server::register_business_handlers`. Server lib.rs handles `WELCOME_KIND`, and CLAUDE.md line 27 says the handlers are registered.
   - Line 125 says "the inbound route calls `phone_stopped` ... `auto_reply_due`". server/src/inbound_text.rs calls both.

   Cut the done parts. Keep the still-open clauses: ReplyFacts moving into messaging (D-1723), and the open sender lines. Saves about 100.
6. **Stale gap, line 66 ("Known gaps (D-2508): the card send does not yet read `capabilities` ... matching by BIZ-058's radius (T249)"):** false now. quotes/src/card_pool.rs imports `capabilities` and `capable_pool`, and T249's radius matching is built (quotes NOTES line 230). Cut both clauses and keep "no portal page changes the answers later" if it is still true. Saves about 25.
7. **Cross-crate repeat, lines 286-287 (task 372):** these restate licensing's `class_changes` owns entries (app/licensing/NOTES.md lines 18-19) almost word for word. Keep the businesses half (`license_reapply.rs`, the 7 a.m. task) and point to licensing NOTES lines 18-19 for `roc_lists`, `class_changes`, `bound_businesses` and `latest_check_active`. Saves about 70.
8. **P3, line 133:** cut the sqlx line. **P4, line 1:** shorten. Saves about 30.
Constraints: lines 44 and 222 are cited (kit/prompts/T601.md, T627.md, T659.md; a pf-2026-11-26 report). Nothing may be added or removed before line 222 (D-6762), so items 1-6 and 8 are in-place edits or emptied lines. Item 7 is below 222 and is free. Keep the 17 `(never N)` lines. When: with T627 (and take T626's ownership off the file first), after T659 and T636.

### `app/quotes/NOTES.md`
Size 10,785 words (about 20,846 tokens). Readers: grep by ID during quotes work. Status: owned by T509 (queued). Already planned: T509 merges 137 task-note lines; budget 70 KB.
1. **Pin, lines 56, 61 and 261:** docs/audits/phase1-audit.md and phase1-audit-part-1.md cite them, so nothing may be added or removed through line 261 of 279. T509's planned merges cannot happen unless the Pinning item (a) is done, or the merged-away lines are emptied in place. The plan row lists the 3 cited lines but not this consequence. It needs a plan change (a) or the blank-line method.
2. **Wrong ID tags, lines 27-34:** `[BIZ-051 PICK-051]` is on formats.rs, notes.rs, the 0157 migration, update_texts.rs and quote_facts.rs, though only line 29 (business_left) is about BIZ-051 and PICK-051. Retag before T509 merges by ID. Fixes an inaccuracy.
3. **P6, purpose lines 2-7 (347 words):** 10 of the 14 tasks named have `**What T### built**` lines (T184, T045, T046, T047, T213, T091, T164, T384, T406, T249). Cut those sentences. Move T185, T186, T247 and T251 to `(task NNN)` lines. Saves about 250.
4. **P1, lines 148-237 (26 lines, 560 words):** shorten. Saves about 280.
5. **P2, lines 109-132 (28 commands):** drop the commands. Saves about 140.
6. **P7 stale clauses:**
   - Lines 25 and 26: "No caller yet (D-1826)" and "No caller yet (T251, D-2203)". `queue_emergency_card` is called by intake/src/cards_out.rs and quotes/src/late_cards.rs.
   - Lines 84 and 222: "No caller yet: T301 stores ... T393 reads". `last_facts` is read by server/src/action_links.rs and `stored_facts` by portals/src/quote_cards.rs; T301 and T393 are DONE.
   - Line 92: "(until T147's provider-accepted count)". T147 is DONE, and `sent_count` (line 25) is the accepted count.
   - Line 193: "Not wired yet (D-2786): ... routes calling `auto_confirm`". portals/src/business_actions.rs and server/src/action_links.rs call it.
   - Line 248: "`page_quotes` keeps arrival order until T441". T441 is DONE, and the page numbers by `shown_numbers` (app/portals/NOTES.md line 342).

   Saves about 70.
7. **Old brand, line 238:** it quotes WORD-014 as "not affiliated with Ask Hava". docs/spec/wording.md line 18 says "Laftly", and the card holds `{brand}`. Write `{brand}` (D-3347). Fixes an inaccuracy.
8. **P3, lines 103 (sqlx part) and 114:** line 114 repeats line 103's prepare command and core's migration recipe. Keep line 103's "never add an expiry" clause. **P4, line 1.** Saves about 45.
Constraints: lines 56, 61 and 261 are pinned (audits). Keep the 4 `(never N)` lines. When: with T509, after T942, T944 and T949. Item 1 needs a plan change before T509 if the full merge is wanted.

### `app/messaging/NOTES.md`
Size 13,153 words (about 25,687 tokens). Readers: grep by ID. Status: owned by T509 (queued). Already planned: T509 merges 143 task-note lines; budget 86 KB; 36 `(never N)` lines keep their own lines.
1. **Copied `## Detail` lines, 318-319 (72 words):** two `(purpose)` lines repeat the CLAUDE.md Detail paragraph inside NOTES.md itself, so they point at their own file. Cut both. Saves 72.
2. **P1, lines 149-230 (22 lines, 472 words):** shorten. Saves about 240.
3. **Wrong ID tags:**
   - Lines 21-27: `[SEC-028]` is on email.rs, receipt_email.rs, mode.rs and mode_state.rs entries.
   - Lines 57-66: `[TXT-011 SEC-018 TXT-009 QH-001]` is on seven outbox-claim continuations that are mostly about TXT-004 and TXT-005-style sends.

   Retag from each line's text before T509 merges. Fixes an inaccuracy.
4. **P7 stale clauses:**
   - Lines 35 and 217: "No caller yet: T357's route". messaging/src/optout.rs calls `queue_optout_confirmation_email`.
   - Line 221: "No caller yet (D-2417)". Line 33 of this file says `intake`'s `run_accepted_quote` calls it, and so does picks/src/settle.rs.
   - Line 31: "no sender wired yet (D-1993)". picks/src/missed_cards_run.rs and open_cards_run.rs call `missed_email_due` and `digest_goes`.
   - Line 197: "Not wired yet: the email path in the worker, the owner-portal pages (T108) and the layout's banner (T101)". email_due.rs exists, and T108 and T101 are DONE.
   - Line 270: "T744's `jobs.final_status` handler is its caller, not yet wired". picks/src/final_status_end.rs calls `expire_job_rows`.
   - Line 3: "Not here yet: ... the email-sending worker handler". That handler is email_due.rs (T470); letters are still absent.

   Saves about 90.
5. **Cross-crate repeat, line 266 ("Retire an index key version"):** the same drill is app/privacy/NOTES.md line 152. Keep it in privacy, which owns `VAULT_INDEX_KEY` rotation, and leave `(change) Retire an index key version: app/privacy/NOTES.md line 152 (D-4748)` here. Saves about 40.
6. **P2, lines 104-139 (21 commands):** drop the commands. Saves about 110.
7. **P6, purpose lines 2-3 and 291:** cut the sentences for T231, T360, T279 and T096, which have their own built lines. T026-T030, T093, T094 and T178 have none, so keep those. Saves about 60.
8. **Self-pointers, lines 292, 295, 301, 302 and 317:** these `(never N)` lines end "More: `(never N)` in NOTES.md.", copied from the CLAUDE bullet and pointing at the line itself. Cut the tail. On line 292, the test name `..._begins_ask_hava` becomes `laftly_*` in the T1010 rename sweep (D-7316); leave that to the sweep. Saves about 30.
9. **P3 line 123; P4 line 1.** Saves about 35.
Constraints: no cited line. Keep all 36 `(never N)` lines. When: with T509.

### `app/calls/NOTES.md`
Size 6,172 words (about 11,741 tokens). Readers: grep by ID. Status: owned by T510 (queued). Already planned: T510 merges 68 task-note lines; budget 39 KB.
1. **Purpose lines 2-5 and 135 (260 words):** two problems.
   - Stale "Not here yet": line 4's who's-calling text (TXT-027) is whos_calling.rs (lines 156 and 162), and its "stored phone approvals (T148)" are built. Line 5's "Not here yet: the stored safety switch (T407)" is safety_switch.rs (line 149), and "read with the switch off until T407" is over.
   - The remaining T076, T077, T078, T079, T262, T390, T080, T378 and T330 sentences have no built lines here. Move them to the end as `(task NNN)` lines, and make line 2 one purpose sentence.

   On line 135, write "the brand number's greeting" for "the Ask Hava number's greeting" (D-3347). Saves about 100.
2. **Superseded gap, line 125:** "Gap: `dial_twiml` does not yet request the dialed leg's status callbacks ... T271 or a harness ...". Line 139 (T271, D-3526) says `dial_twiml` now adds `statusCallback`. Cut the gap sentence. Saves about 35.
3. **Line 25:** "which `picks`' line retry read until T667 (now `pick_has_line`, D-1688)". picks/src/settle.rs reads `pick_has_line` only, so cut the history clause. Saves about 12.
4. **P1, lines 92-134 (10 lines):** shorten. Saves about 110.
5. **P2, lines 70-83 (12 commands):** drop the commands. Saves about 65.
6. **P3 line 69; P4 line 1.** Saves about 30.
Constraints: no cited line. When: with T510, after T662 and T403.

### `app/privacy/NOTES.md`
Size 7,826 words (about 15,030 tokens). Readers: grep by ID. Status: owned by T510 (queued). Already planned: T510 merges 73 task-note lines; budget 46 KB.
1. **Key-rotation recipe in four lines, 73, 141, 143 and 152, plus messaging line 266:** line 143 says it "supersedes NOTES.md's 'Rotate a key' line", which is line 73. Merge 73, 141 and 143 into one `[PRIV-023 PRIV-024] (change) Rotate a key` line covering `rotate_batch`, `rotate_business_batch` and `rotate_photos`, the error-row rule and D-3517. Keep 152 (the index key) as the one home of the messaging drill. Saves about 80.
2. **P1, lines 96-138 (10 lines):** shorten. Saves about 110.
3. **P2, lines 27 and 86-94, and run line 81 (40 words):** line 81 lists four `cargo test` runs that tests/README.md already gives. Cut it. Saves about 90.
4. **Line 174:** "not yet in `vault_readers.rs` READERS" is false. tests/security/tests/vault_readers.rs lines 11 and 29 list both readers. Cut that clause and keep "nor `rotate_batch`" unless that is checked too. Fixes an inaccuracy; saves about 8.
5. **P3 line 75; P4 line 1.** Saves about 30.
Constraints: no cited line. Keep the 22 `(never N)` lines. When: with T510.

### `app/jobs/NOTES.md`
Size 5,509 words (about 10,537 tokens). Readers: grep by ID. Status: owned by T510 (queued). Already planned: T510 merges 69 task-note lines; budget 36 KB; line 108 pinned.
1. **P1, lines 79-131 (17 lines, 363 words):** shorten. Saves about 190.
2. **P2, lines 66-76 (11 commands):** drop the commands. Saves about 60.
3. **P3, lines 62-63:** line 62 is the migration recipe (point to core NOTES lines 59-60) and line 63 is the generic run line. Saves about 35.
4. **P6, purpose lines 2-3:** cut the T247, T097, T230 and T315 sentences, which have built lines. Move T032 and T366 to `(task NNN)` lines. Saves about 40.
5. **P4 line 1.** Saves 14.
Constraints: line 55 is pinned (audits) and line 108 is pinned (kit/prompts/T510.md, T819.md). Nothing may be added or removed through line 108, so items 1-4 are in-place edits or emptied lines. When: with T510.

### `app/licensing/NOTES.md`
Size 6,282 words (about 12,014 tokens). Readers: grep by ID. Status: owned by T510 (queued). Already planned: T510 merges 84 task-note lines; budget 39 KB.
1. **Lines 41 and 101:** "LIC-027 is partial here: the read-back is the ROC's only; other agencies' come with T180" (and "partial until T180") is inaccurate. T180 is DONE and built the live lookup (lines 104-109). `service::read_back` (service.rs lines 246-274) is still ROC-only, and the non-ROC checklist is businesses' `holder_offer` (app/businesses/NOTES.md lines 64 and 258). Write "the read-back is the ROC's only; no task adds other agencies' (D-267)", or name the owning task if the plan has one. Fixes an inaccuracy.
2. **Lines 130 and 140:** "Not wired yet: T302 calls the writers ... builds the source ... calls `signup_record`" is stale. T302 is DONE, and server/src/business_signup.rs calls `signup_record`. Cut it. Saves about 40.
3. **P1, lines 120-142 (7 lines):** shorten. Saves about 75.
4. **P2, lines 79-84:** drop the commands. Keep line 65's `tests::class_` filter. Saves about 30.
5. **P6, purpose line 2 (33 words):** all five tasks have built lines, so cut it to the crate's purpose, or drop it. Saves about 30.
6. **P4 line 1.** Saves 14.
Constraints: no cited line. Keep the `(never 21)` line. When: with T510.

### `app/core/NOTES.md`
Size 4,186 words (about 8,239 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 47 task-note lines; budget 30 KB.
1. **Line 57 ("Add a dependency ... `[workspace.dependencies]` and `kit/allowed_crates.txt` ... a `docs/decisions.md` entry (BUILD_BRIEF.md line 122)"):** repeats root CLAUDE.md, Quality bullet 1 ("New library: docs/decisions.md entry ... and cargo-deny pass"). Keep only the core-specific part (`workspace = true`, `kit/allowed_crates.txt`) and point to the root. Saves about 20.
2. **Line 67 (generic run line):** cut it. Line 60's integration run stays, because it names two specific tests. Lines 59-60 become the single migration recipe that P3 points to. Saves about 15.
3. **P1, lines 81-101 (10 lines):** shorten. Saves about 110.
4. **Purpose line 2:** "T014 derived IDs and webhook dedupe; T291 the brand as data". Neither task has a note here. Move both to `(task 014)` and `(task 291)` lines with their IDs. 0 words saved; it moves history out of the purpose line.
5. **P4 line 1.** Saves 14.
Constraints: line 74 is pinned (audit), so nothing may be added or removed through line 74; items 1, 2 and 4 are in-place edits. Keep the 2 `(never N)` lines. When: with T629, after T132.

### `app/ops/NOTES.md`
Size 2,986 words (about 5,809 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 52 task-note lines; budget 21 KB.
1. **Line 57 vs line 73:** line 57 says "only `payments::handlers::charges_paused` calls it". Line 73 (T408) says server's release_sink.rs and release_hold.rs read it too, and the code agrees. Cut 57's "only ... calls it" clause and keep "texts never read it, D-133". Fixes an inaccuracy; saves about 10.
2. **Line 2 is stale but pinned:** "nothing reads a switch yet" is false; `is_paused` has callers in 17 files outside ops. Line 2 is cited by docs/audits/phase1-audit.md, so its text cannot change without Pinning item (a). Until then, add a correcting `(purpose)` line at the end.
3. **P1, lines 41-51 (11 lines):** shorten. Saves about 120.
4. **P3, lines 27 (prepare part) and 28.** Saves about 30.
5. **P4 line 1.** Saves 14.
Constraints: line 2 is pinned (audit). When: with T629.

### `app/adapters/NOTES.md`
Size 3,179 words (about 6,494 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 34 task-note lines; budget 23 KB; nothing added or removed before line 26 (D-6772).
1. **P1, lines 69-82 (10 lines, including `(kit 8)` on line 80):** shorten. Saves about 110.
2. **P3, line 49 (generic run line).** Saves about 20.
3. **Purpose line 2:** "T018 adds the webhook signature checks" is in the future tense; T018 is DONE. Write "added". Fixes an inaccuracy.
4. **P2 (2 commands); P4 line 1.** Saves about 20.
Constraints: line 26 is cited (kit/prompts/T132.md, T629.md, pf-2026-11-26). When: with T629.

### `app/businesses/CLAUDE.md`
Size 903 words (about 1,804 tokens). Readers: every session that touches the crate, loaded automatically. Status: free. No task's files list it: the plan row assigns it to T627, but T627's files in kit/tasks.json leave it out, so T627 needs the file added to its list. Already planned: T627 cuts only lines its notes repeat.
1. **Purpose, line 4:** "T041 built the account status ... (D-112)" repeats the six `(task 041)` lines in NOTES.md. Keep the first sentence. Saves about 40.
2. **Line 27, stale clause:** "business text sends do not yet check `may_text`" is false. app/messaging/CLAUDE.md line 39 (T573) says a business row is sent only after `may_text`. Cut the clause in place. Saves about 10.
3. **P5, lines 36-37.** Saves about 45.
Constraints: lines 19, 26 and 28 are pinned (audits). Line 27 sits between pinned lines, so edit it in place only. When: any time no businesses task is in flight (docs/code-docs.md section 2), or with T627 once its files include this file.

### `app/core/CLAUDE.md`
Size 769 words (about 1,469 tokens). Readers: loaded automatically. Status: free (plan row: T629; T629's files leave it out). Already planned: T629 cuts only lines its notes repeat.
1. **Line 8:** "No `unsafe`, no `#[allow]` without a reason, functions under 50 lines (workspace `Cargo.toml` and `clippy.toml`, D-585)" repeats root CLAUDE.md, Quality bullet 2. Cut it, or reduce it to the D-585 pointer. Saves about 20.
2. **Purpose, line 4:** "T011 added settings, ... T728 the one compiled-in copy of the homeowner Terms;" ends in ";" where the split cut it. Move the T011, T012 and T013 history to NOTES.md as `(task 011)`, `(task 012)` and `(task 013)` lines (none exist; T728 has one) and end the sentence with ".". Saves about 35.
3. **Line 28 is broken text:** "gets an explicit `GRANT ... Guarded by" is cut mid-backtick. It is cited by kit/prompts/T629.md, so T629 must fix the text and its prompt's citation together, or leave the line alone.
4. **P5, lines 33-34.** Saves about 45.
Constraints: lines 23 and 28 are cited (kit/prompts/T629.md), so items 1 and 2 are in-place edits. When: with T629 once its files include this file.

### `app/catalog/NOTES.md`
Size 1,683 words (about 3,247 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 20 task-note lines; budget 11 KB.
1. **Line 21:** "(the server does not call it yet; D-748 says the first task with a start-up pool calls it)" is stale. server/src/catalog_start.rs calls `load_embedded`. Cut it. Saves about 18.
2. **Purpose line 2:** "Not here yet: the not-offered reply (T043)" is stale; T043 is DONE. Cut that item. Saves about 8.
3. **P1, lines 33-44 (3 lines); P3, lines 23-24; P2; P4.** Saves about 75.
Constraints: no cited line. When: with T629.

### `app/quotes/CLAUDE.md`
Size 770 words (about 1,450 tokens). Readers: loaded automatically. Status: free (plan row: T509; T509's files leave it out). Already planned: T509 cuts only lines its notes repeat.
1. **Purpose, line 4:** the T044 sentence repeats the `(task 044)` notes. Saves about 35.
2. **Line 24, "`page_quotes` keeps arrival order until T441":** stale; T441 is DONE (app/portals/NOTES.md line 342). Cut the clause. Saves about 8.
3. **P5, lines 27-28.** Saves about 45.
Constraints: a citation `app/quotes/CLAUDE.md` line 55 points past this file's 28 lines, so it pins nothing. When: with T509 once its files include this file.

### `app/licensing/CLAUDE.md`
Size 558 words (about 1,305 tokens). Readers: loaded automatically. Status: free (plan row: T510; T510's files leave it out). Already planned: guide lines its notes repeat.
1. **Purpose, line 4:** the T034 sentence repeats the six `(task 034)` notes. Saves about 30.
2. **P5, lines 30-31.** Saves about 45.
Constraints: line 13 is pinned (audit); line 4 may change in place. When: with T510 once its files include this file.

### `app/catalog/CLAUDE.md`
Size 343 words (about 621 tokens). Readers: loaded automatically. Status: free (plan row: T629). Already planned: guide lines its notes repeat.
1. **Purpose, line 4:** move the T021 and T177 sentences to NOTES.md as `(task 021)` and `(task 177)` lines; none exist. Saves about 30.
2. **P5, lines 14-15.** Saves about 45.
Constraints: line 7 is pinned (audit), so item 1 is an in-place edit. When: with T629.

### `app/site/NOTES.md`
Size 4,195 words (about 8,024 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 65 task-note lines; budget 27 KB.
1. **Line 22 vs line 55:** line 22 (T166) lists DM Sans 400/500/700 files as assets. Line 55 (T617) says the variable `dm-sans-latin-wght-normal.woff2` is the only DM Sans file `site.css` names. Make line 22 describe only the Gelasio files and point to line 55. Fixes an inaccuracy; saves about 15.
2. **Line 35, "`texting_on` is passed `false` until T526":** stale, since line 56 (T769) wires it. The line is pinned by docs/audits/phase1-audit.md, so leave it and let line 56 stand as the current fact, unless Pinning item (a) is done.
3. **P2 (5 commands), P1 (line 12), P4 (line 1).** Saves about 50.
Constraints: line 35 is pinned; nothing may be added or removed through line 35. Otherwise tight. When: with T629.

### `app/ai/NOTES.md`
Size 2,242 words (about 4,295 tokens). Readers: grep by ID. Status: owned by T629 (queued). Already planned: T629 merges 11 task-note lines; budget 14 KB.
1. **Purpose line 3:** "T025 adds ..., T163 the AI-019 writer" is in the future tense; both are DONE. Write "added". Fixes an inaccuracy.
2. **P3 line 40; P1 lines 51-57 (2); P4 line 1.** Saves about 60.
Otherwise tight. When: with T629.

### `app/messaging/CLAUDE.md`, `app/privacy/CLAUDE.md`, `app/calls/CLAUDE.md`, `app/jobs/CLAUDE.md`, `app/site/CLAUDE.md`, `app/adapters/CLAUDE.md`, `app/ops/CLAUDE.md`, `app/ai/CLAUDE.md`, `app/recovery/CLAUDE.md`
Sizes 774, 588, 656, 513, 370, 628, 396, 435 and 396 words. Readers: loaded automatically. Status: free; no queued task lists them (the plan rows name T509, T510 and T629). Already planned: guide lines their notes repeat.
1. **P5 in each, the last two lines.** Saves about 45 a file, about 405 in all.
2. **privacy, line 38:** an INT-044 bullet sits after the blank line 37, outside `## Never break` and directly above `## Detail` (line 39). Swap lines 37 and 38 so the bullet joins the list; the line count does not change. Fixes structure.
3. **privacy line 4, jobs line 4 and adapters line 4:** each Purpose ends in ";" where the split cut it ("...(PRIV-003, PRIV-004);", "...T014 quote-page tokens;", "T016 built Twilio texting, voice and Verify;").
   - privacy: end it with ".".
   - jobs and adapters: line 4 is pinned (audits), so leave it.
4. **ops, line 16:** "is read only by `payments`' `charges_paused`" is inaccurate. server's release_sink.rs and release_hold.rs read `safe_mode_on` too (ops NOTES line 73, T408). The line is pinned by docs/audits/phase1-audit.md. Fix it through Pinning item (a), or add a correcting bullet at the end of `## Never break`.
5. **Old brand:** ops line 4 ("Ask Hava's operating records") and recovery line 4 ("keeps Ask Hava recoverable") are both pinned by docs/audits/phase1-audit.md. Write "Laftly's" and "Laftly" (D-3347) once Pinning item (a) is done.

   The `askhava-*` package names and `ASKHAVA_*` keys in all 28 files, and `..._begins_ask_hava` in messaging CLAUDE line 7, belong to the T1010 rename sweep (D-7316). Leave them to it.
Constraints: pinned (audits) are adapters 4 and 11, ai 12, jobs 4 and 23, ops 4, 12 and 16, and recovery 4 and 10. messaging line 7 is cited by kit/prompts/T509.md and T580.md. A citation to jobs line 44 points past the file's 30 lines and pins nothing. When: any time no task writes that crate, or with its compaction task once that task's files include the guide.

### `app/recovery/NOTES.md`
Size 1,329 words. Already tight: no cross-references, no run commands, no stale clauses found. Only P4 (line 1) applies; saves 14.

Group total: about 5,500 words removable of 91,863.
