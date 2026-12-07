# Fable's rulings on GROK-PF9 (December 7, 2026, about 00:36Z)

Fable checked every BLOCKER and RED against main; all five hold.
- T120-1, T632-1, T222-1 and T968-1 are confirmed as Grok wrote them.
- T631-1 is confirmed with one difference: `app/server/tests/door_matrix.rs:1027` uses class `R-39`, so the worker must not copy that class. `CR-37` is confirmed at `app/licensing/src/tests/class_map.rs:36`.

T630 was claimed at 00:30Z, so its prompt stays as it is for that attempt. T863 and T901 were running.

## Rulings and decisions

1. **T630 scope: accept the current scope (D-6789).**
   - If T630 reports a plan gap, its retry prompt adds: "A pre-code emergency message raises the TXT-024 alert at the code-step replay, never earlier. The page path has no line number: decide paused from the stored line (`!texting_on || state.paused()`) or the owner pause, then call `emergency_plan`; `opted_out` is false on the page path, and the opted-out case asserts the calls handler places no call."
   - T119 adds: "J4 step 2 completes the code step before asserting the alert."
   - New **T634** (build, phase 2; deps T126 and T630; about 5 files, 300 lines) makes two changes. The served web chat reads the stored safety switch on every turn (CALL-019). A web-chat alert carries a subject kind that the owner's call press can resolve (OPS-028). The planner takes `owns` from the files T630-4 and T630-5 cite.
2. **T568 on a paused line: accept it (D-6790).** T568 adds: "A paused line is accepted: the Done text waits until the line reopens, as every job text does; logged in docs/decisions.md."
3. **T548's size: split it (D-6791).** Raising the budget to 1,500 lines would break the build cap.
   - Delete T548's sentence "it covers every money and pick route first and lists the rest in the task report for a plan change". T548 keeps the money and pick routes and cells.
   - New **T633** (harness; owns `tests/integration/tests/browser_tamper.rs`; deps T548; 1 file, 800 lines) covers the link-token, homeowner and complaint routes plus the page scan, and closes TD-SEC-14.
   - Wherever T548 is a dep of T549, T550 or T125, T633 is added beside it.
4. **TD-PRIV-02 closure: (a) (D-6792).** T120 lists D-6693 and replaces "No full closure if any residual or unavailable capture." with: "The journey Sentry and AI-input clauses are the one allowed residual, recorded for T958, which closes TD-PRIV-02; any other residual or unavailable capture blocks closure."
5. **Conversation-address routing: (a) (D-6793).**
   - T632 adds: "Route T578's two opted-out pick email template IDs inside `email_address` as a guarded `EmailTo::Homeowner` branch (pattern `email.rs:777`), so the drain needs no change."
   - "keep their behaviour and signatures" gains "for every existing template".
   - The two template IDs are copied word for word from T578 into both prompts. No `owns` change.
6. **The sign-up limit (D-6794).**
   - **In CI:** T533, T968 and T958 add: "Every spec making a real sign-up sets its own distinct fake `x-real-ip` (192.0.2.x, unused by any other spec) on the page's context, as `portal_form_errors.spec.ts:98`." T967 adds: "the adapter signs up on the passed page."
   - **Local re-runs:** T851 adds `portals.signups_per_ip:ip:127.0.0.1` to the D-5998 clear list.
7. **J1 full and the late clock: (a) (D-6795).** T222 (already harness) owns `tests/e2e/j1_homeowner.spec.ts`, "solely so `seedHvacBusinesses` takes `checked_at` and `created_at` from `control.now()`; no assertion changes". Files go from 3 to 4.
8. **T222's budget and wording: (a) (D-6795).** T222's `budget.lines` rises to 800, the harness cap. The T222-2, T222-3 and T222-4 wording goes in as Grok proposes; T222-4 is the conditional sentence, with no new dep.
9. **The frontier and the scans (D-6796).**
   - D-6334 is reworded to "pre-audit tasks that own `app/` or `migrations/`; `tests/e2e/` sentinel tasks and runner-only T538 run beside it (T126)".
   - T971 and T972 read: "an unused dependency is removed here (`Cargo.lock` is a common path)".
   - T971 may close cross-shard duplicate groups, editing both sides.
10. **T851: (a) (D-6797).** No `claude/wip/T851*` ref exists on origin, so the continuation wording is dropped. T851:
    - starts from the TESTS-13 drafts;
    - narrows HOLD, Away and BUSY to T960;
    - opens the quote form from the 5 p.m. email;
    - adds "match the Done text by containment".
11. **T631's ROC class: (a) (D-6798).**
    - T631's goal reads: "the check comes from `import_roc_list` dated today in Arizona with the fake number Active in `CR-37` (not door_matrix's `R-39`), then `check_license`; `checked_at` is the database clock".
    - Its acceptance adds: "the latest ROC list holds a class covering the job".
12. **Fake phone numbers: (a) (D-6799).**
    - T222, T851 and T967 add: "Each journey picks fake numbers no other e2e or a11y spec uses (rg at claim); record any reuse in docs/decisions.md."
    - T222 and T851 also add: "keep `Journey` and `Candidate` structurally equal and keep these export names."

## MINORs (D-6799)

- **Applied as Grok proposes:** T548-2 to T548-5, T568-1, T631-2, T632-2 (a new `ConversationSend` purpose and grant), T851-5, T967-1, T967-2, T967-3 and T120-2.
- **Changed:** T632-3's `READERS` row moves to T947 (harness, already a dependent of T632), which gains `tests/security/tests/vault_readers.rs` for that one row.
- **Skipped:** the T630-5 ownership option, since T634 covers it.

**Not ruled:** crosscheck section 5 says T863 may drop the SMS code before T119 sets a homeowner number. T863 is running, so its hand-in should be checked for this.
