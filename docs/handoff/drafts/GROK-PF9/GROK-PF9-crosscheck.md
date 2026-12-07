# GROK-PF9 crosscheck: items that span several tasks

Snapshot: `repo/` at branch `claude/plan-grok-pf8`, commit b98e144, plus `wip/T222-a6.diff`. Same rules as `GROK-PF9.md`: full repo paths, quotes script-checked, fake data only, and **can't tell (not in the snapshot: X)** for absent files. Ordering was computed transitively over all 959 records in `kit/tasks.json`.

Order of the 16 tasks today: T630 comes before every listed task except T568, T222 and T851; T568 comes before every listed task except T630 and T548. T222 and T851 come before T971, T972, T967 to T969 and T120. T548 comes before T971, which comes before T972 (T548 is unordered with T967 to T969 and T120). T967 comes before T968 and T969, which come before T120. T549, T550 and T125 come after T971, T972, T120 and T548; T632 and T631 come after all 14 others. **Unordered pairs that matter (outside the list):** T119 with T222, T851 and T863; T533 with T968; T793 with T632 and T578; T538 with T971. No listed task adds a migration, and no two listed tasks own the same file.

---

## 1. One sign-up budget for the whole e2e run (T533, T851, T968; later T958 and T532)

- The limit is per IP per Arizona day on real time: `app/portals/src/limits.rs:50` “pub const SIGNUPS_PER_IP: Limit = Limit::daily("portals.signups_per_ip", 5);” with `app/server/src/business_signup.rs:649` “let now = Timestamp::now();”. Clock advances never reset it.
- Count per CI run: main 3, then late in file order T533's `j1_j2_web_email` (4), T851's `j2_full` (5), T968's `sentinel_j2` (6: refused). T853 makes none (D-6764); T222 and T852 make none.
- Effects: **T968-1 RED** (counted once there; whichever of T533 and T968 lands second goes red). **T851-4 MINOR** is the separate local re-run point. T958's planned replays (`kit/tasks.json:39905` “Replay J1/J2/J4 and variants”) would add more. T532's a11y sign-ups count only if the a11y run uses the same database and day: can't tell (not in the snapshot: `.github/`).
- One rule covers all of them: *every late spec that makes a real sign-up after the 3rd sets its own `x-real-ip` on the page's context*, the existing precedent at `tests/e2e/portal_form_errors.spec.ts:98` “await page.context().setExtraHTTPHeaders({ "x-real-ip": OWNER_TEST_IP });”. Decision 6.

## 2. The TD-PRIV-02 closure chain (T968, T969, T120, T958)

T968 and T969 record the journey Sentry/AI-input residual (`kit/prompts/T968.md:11` “and T958 runs after this task; name it as the residual and add no Sentry stub.”). T120 must pass TD-PRIV-02 in full and is told `kit/prompts/T120.md:9` “No full closure if any residual or unavailable capture.” T958, after T120, is the task that closes it (`kit/tasks.json:39905` “prove TD-PRIV-02 for every reached surface or keep Gate C blocked”). Fix once in T120 (**T120-1 BLOCKER**); T968 and T969 need no change. T971's frontier wording (T971-1) is the related ordering note. Decision 4.

## 3. Fake phone numbers reused within one e2e run (T222, T851, T967, T119)

- **0142:** `tests/e2e/j2.ts:22` “export const RECORD_PHONE = "+19285550142";” is also J1's homeowner (`tests/e2e/j1_homeowner.spec.ts:36` “const HOMEOWNER = "+19285550142";”), and the TD row for J1 names it (`docs/test-design.md:78`). Once T119 sends real homeowner texts, the J2 count breaks: **T851-5 MINOR** (counted there).
- **0176 and 0178:** `tests/e2e/homeowner_portal_served.spec.ts:22` “const HER = { phone: "+19285550176", wrongCodePhone: "+19285550178", street: "76 Example Way" };” seeds a vault contact in `main`. The T222 WIP's J1 homeowner is 0176 (WIP line 27; chosen to avoid 0142), and T851's draft decline homeowner is 0178 (`docs/handoff/drafts/TESTS-13/j2_full.spec.ts.txt:15`). Effect can't tell without a run (vault index matches within a run; `stand_ins/` absent). Not counted.
- **0180 to 0184 and 0190s:** T222's staff lines and `tests/e2e/web_chat_errors.spec.ts:19` overlap T967's canaries: **T967-2 MINOR** (counted there).
- Smallest common fix: one sentence in T222, T851 and T967: *each journey picks fake numbers no other e2e or a11y spec uses (rg at claim); record any reuse in docs/decisions.md*. Decision 12.

## 4. J1 and J2 helpers several later tasks reuse (T222, T851, T852, T853, T532, T533)

- T533's draft imports `signup`, `activate`, `statement` from `./j2_full` and passes a j1_full `Journey` to them (`docs/handoff/drafts/TESTS-17/j1_j2_web_email.spec.ts.txt:271` “await signup(j);”). T853 and T532 import further names. T222's WIP `Journey`/`Candidate` and T851's draft are field-for-field equal today. One sentence in T222 and T851 protects the reusers: *keep `Journey` and `Candidate` structurally equal and keep these export names*.
- Still missing from T222's WIP: the keyboard `Driver` (T532, D-6771) and locale vectors (T852's Spanish variant): part of T222-5's budget point.
- **Late clock (T222-1):** T852's `j1_full_variants` also sorts before `j1_homeowner`; T222-1's fix covers both. T852 reusing `importRoc` after J1 full's day-3 jump: can't tell without a run.
- No common owned file between T222 and T851 (later co-owners T960, T961 and T967 depend on both), so either merge order works.

## 5. T119 ordering against T222, T851, T863 and T630

- **T222 and T119** unordered: T222-4 (M03 narrowing valid only before T119).
- **T851 and T119** unordered: T851-5 (record phone = J1 homeowner).
- **T863 (T851's dependency through T568) and T119** unordered: T863 offers email or a call whenever homeowner texting is not live, and the keyed harness has no homeowner number until T119 (`app/businesses/src/texting_switch.rs:42` “if !launch.is_some_and(|launch| launch <= now) || number.is_none() {”). Before T119, T851's page pick (and `j1_homeowner` step 6) could lose the SMS code. Fix in T863: *no configured homeowner number keeps the SMS code*, or add T119 to T863's deps (cycle not checked). Not counted (T863 is outside the list).
- **T630 and T119:** T119 depends on T630 for J4 step 2; the alert for a pre-code gas message comes only at the code-step replay (T630-1), and the served chat never asks for the safety call (T630-4). Decision 1.

## 6. Stage-5 frontier and the duplicate scan (T971, T972, T548, T538, T120 and T967 to T969)

- T971 depends on T548 (`kit/tasks.json:67780` “"T548",”), so if T548 stops (T548-1), T971, T972 and the audits wait. T548 waits on T119.
- T120, T967, T968, T969 and T538 sit outside T971's deps (T971-1).
- Older-scanner duplicate results (indicative only; the snapshot's scanner and KEEP list are absent): 21 findings; 10 non-server groups (over T971's 14-file budget if every one is merged; can't tell), 9 server-only, 2 cross-shard. A cross-shard pair: `app/messaging/src/mode.rs:394` “fn claim(action: &'static str, kind: &'static str, id: Uuid) -> AuditEntry {” equals `app/server/src/vendor_alerts.rs:188` “fn entry(action: &'static str, kind: &'static str, id: Uuid) -> AuditEntry {”. T971 owns `app/` but must defer server groups; T972 may not touch non-server files. Decision 9.

## 7. PICK-045 Done text: T568 template against T851's J2 wording

T851's step quotes three sentences (`kit/prompts/T851.md:75` “The homeowner picks it and gets "Done. <Business> has your pick. We'll text you when they accept." (PICK-045)”), while T568's template and the spec have a fourth (`docs/spec/quotes-pick.md:49` “Laftly: Done. <Business> has your pick. We'll text you when they accept. You can still pick another quote on your page.”). The TESTS-13 draft matches by containment (`docs/handoff/drafts/TESTS-13/j2_full.ts.txt:357` “toContainText("Example Plumbing Co has your pick");”), so nothing goes red. One-line safeguard in T851: *match the Done text by containment*. Not counted. T222's WIP checks only that no homeowner text is queued twice, which one Done text per pick keeps.

## 8. Unowned files the fixes touch

- **`app/messaging/src/email_due.rs` (T632, T578, T793):** the drain is the T632-1 gap. If decision 5 takes the ownership route, T793 (stage 6, owns it) needs a deps order against T632; today T793 is unordered with both.
- **`tests/e2e/j1_homeowner.spec.ts` (T222-1):** last owned by T890, an ancestor of T222, so adding it to T222 needs no new order. Alternative owner `tests/e2e/playwright.config.ts` (to run `j1_homeowner` before J1 full) belongs to T967, which runs after T222.
- **T631 and T942:** the class point in T631-1 applies to any T942 fixture that makes a check row by SQL with no ROC list; T942's other fixtures were not in scope.

## 9. Checked and fine across the list

- No two listed tasks own the same file; no migration in any of the 16.
- GROK-PF7's T967 note is fixed (T222 and T851 now in T967's deps). GROK-PF8's T942 RED is the subject of T631 (closed for account status, open for class, T631-1); GROK-PF8's T578 blocker is half closed by T632 (T632-1).
- FEE-015 (T567) unblocks both T222 and T851; the T994 pick email is built.

## Can't tell (applies across tasks)

- `.github/`, `scripts/`: whether e2e and a11y use one database per Arizona day (sign-up totals); whether CI enforces budgets or context drift; the stored `context_pct` values match no formula reproducible from the snapshot (group 6's stale-budget items were dropped for this reason).
- `stand_ins/`, `twin/`: Verify per-destination behaviour, call logs, the stand-in card read; no e2e or Playwright run was possible.
- `docs/decisions.md`: full texts of the cited D-entries; whether the T222 WIP's decisions hunk applies and whether D-5641 is free.
- `Cargo.lock`, no .git: whether `claude/wip/T851-a2` and T863's WIP exist.
- `kit/layers.json`, `kit/plan.lock`, `kit/prompts/T126.md`: T971/T972's cited lines and KEEP list.
- Whether T548's remaining matrix fits 600 lines (T548-1).

---

## Decisions for Casey

Each has options so no worker waits on you; the first option is the smallest plan change.

1. **T630 web-chat emergency scope (T630-1, T630-4, T630-5; T119 J4).** (a) Accept: the alert comes at the code-step replay, J4 step 2 finishes the code step, the served safety-call switch and the alert's call press are logged follow-ups. (b) Give T630 `app/intake/src/web_chat.rs` for a pre-code alert keyed on the message ID. (c) Add the per-turn switch read to T119's scope.
2. **T568 Done text on a paused line (T568-2).** (a) Accept: the text waits until the line reopens, as every job text does. (b) A closed homeowner line also falls back to the email.
3. **T548 size (T548-1).** In every option, delete the goal's hand-in-partial sentence. (a) Raise `budget.lines` to 1,500. (b) Split: T548 keeps money and pick routes and cells; a new harness task after it takes link-token, homeowner and complaint routes plus the page scan. (c) Keep 600 and accept a possible stop.
4. **TD-PRIV-02 closure (T120-1).** (a) T120 lists D-6693 and records the journey Sentry/AI-input clauses as the one allowed residual; T958 closes TD-PRIV-02. (b) Move TD-PRIV-02 from T120's tests to T958's.
5. **Conversation-address routing (T632-1).** (a) T632 routes T578's two named template IDs inside `email_address` as a guarded branch (no new file). (b) T632 also owns `app/messaging/src/email_due.rs` (files 4 to 5) and T793 gets a deps order.
6. **Sign-up limit in e2e (T968-1, T851-4).** (a) T968 sets its own `x-real-ip`; T967's adapter signs up on the passed page. (b) The general rule in section 1 for every late spec after the 3rd sign-up (covers T958 replays). For local re-runs, (a) add the sign-up bucket to the D-5998 clear list, or (b) recreate the database.
7. **J1 full and the late clock (T222-1).** (a) T222 owns `tests/e2e/j1_homeowner.spec.ts` to seed check times from the app clock. (b) T222 owns `tests/e2e/playwright.config.ts` to run `j1_homeowner` first (can't tell whether J1 full then tolerates `j1_homeowner`'s advances).
8. **T222 budget and wording (T222-2 to T222-5).** (a) Raise `budget.lines` to 800 and apply the three wording fixes. (b) Keep 600 and move the keyboard `Driver` and locale vectors to T532 and T852.
9. **Frontier and scans (T971-1, T971-2, T972-1).** (a) Reword D-6334 to *pre-audit tasks that own `app/` or `migrations/`*; sentinels and T538 run beside. (b) Add T120, T967 to T969 and T538 to T971's deps. For unused crates: (a) remove in-task, `Cargo.lock` is a common path, or (b) T126 accepts a reported finding. Optionally let T971 close cross-shard duplicate groups.
10. **T851 stale continuation and HOLD/Away/BUSY (T851-1, T851-2, T851-3).** (a) Start from the TESTS-13 drafts, narrow HOLD/Away/BUSY to T960, open the quote form from the 5 p.m. email. (b) Name the existing WIP ref if one survives.
11. **T631 class (T631-1).** (a) The check comes from an imported ROC list with a class covering the job (`CR-37`), then `check_license`. (b) Keep SQL but require an `agency_record` class row in the same fixture.
12. **Fake phone policy (section 3).** (a) One sentence in T222, T851 and T967: unique numbers per journey, checked by rg at claim. (b) Leave as is and log the 0176/0178 reuse as accepted.
