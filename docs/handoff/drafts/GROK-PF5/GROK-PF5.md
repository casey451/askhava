# GROK-PF5: pre-claim plan-gap audit of 35 tasks

Snapshot: `main` 739961b with `kit/tasks.json` and prompts from plan PR 1883. Every `path:line` below exists in that snapshot and every quote was script-checked against it (each quote appears within 3 lines of its anchor). Fake data only.

How this was checked: six read-only group audits, then a combiner pass that re-verified every BLOCKER and RED against the files, re-ran the ancestry and migration checks over all of `kit/tasks.json`, and reconciled findings that span groups (see `GROK-PF5-crosscheck.md`). The snapshot has no `.github/`, `scripts/`, `docs/decisions.md` or `Cargo.lock`, so anything that needs them is marked "can't tell". One group compiled T942's drafts in a scratch copy using `Cargo.lock`, catalog, legal, font and brand files copied from the Nov 30 package; those compile results carry that caveat. Nothing else was built; all other REDs come from reading the code.

"Depends on T### not yet built" means a dependency in `deps` creates the missing file; it is not counted as a gap.

## Summary (job order)

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---|---|---|
| T567 | GAPS | 1 | 0 | 2 |
| T568 | GAPS | 0 | 1 | 2 |
| T901 | GAPS | 0 | 0 | 3 |
| T971 | CLEAR | 0 | 0 | 0 |
| T972 | CLEAR | 0 | 0 | 0 |
| T569 | GAPS | 1 | 0 | 1 |
| T792 | GAPS | 0 | 0 | 1 |
| T793 | CLEAR | 0 | 0 | 0 |
| T797 | CLEAR | 0 | 0 | 0 |
| T984 | GAPS | 0 | 0 | 1 |
| T821 | GAPS | 1 | 0 | 1 |
| T825 | GAPS | 1 | 0 | 2 |
| T900 | GAPS | 0 | 0 | 4 |
| T960 | GAPS | 1 | 0 | 0 |
| T961 | CLEAR | 0 | 0 | 0 |
| T962 | GAPS | 2 | 0 | 0 |
| T942 | GAPS | 1 | 1 | 2 |
| T943 | GAPS | 2 | 1 | 1 |
| T944 | CLEAR | 0 | 0 | 0 |
| T945 | GAPS | 0 | 0 | 1 |
| T946 | GAPS | 0 | 0 | 1 |
| T947 | GAPS | 2 | 0 | 2 |
| T948 | GAPS | 0 | 0 | 2 |
| T949 | CLEAR | 0 | 0 | 0 |
| T988 | CLEAR | 0 | 0 | 0 |
| T950 | GAPS | 0 | 0 | 1 |
| T979 | CLEAR | 0 | 0 | 0 |
| T989 | GAPS | 1 | 0 | 0 |
| T951 | CLEAR | 0 | 0 | 0 |
| T952 | CLEAR | 0 | 0 | 0 |
| T953 | GAPS | 0 | 0 | 2 |
| T991 | GAPS | 1 | 0 | 2 |
| T992 | CLEAR | 0 | 0 | 0 |
| T234 | CLEAR | 0 | 0 | 0 |
| T297 | CLEAR | 0 | 0 | 0 |
| **Total** | **21 GAPS, 14 CLEAR** | **14** | **3** | **31** |

Fix first (stage 5 starts next): T567's line budget, T568's ownership line for `app/server/tests/confirm_route.rs:944`, then the T567 coverage wording. Of stage 6, the most expensive traps are T942/T943 (one common pick-fixture fix, see crosscheck), T962 (two), T947 (two) and T991 (layer rule).

---

# Stage 5

## T567 (first card authorization at the Confirm press): GAPS (1 BLOCKER, 2 MINOR)

PF4's J3 gap is fixed: T567 now owns `tests/e2e/j3.ts`, and the removed refusal is asserted only at `tests/e2e/j3.ts:282` “Accept the updated card authorization in your portal, then confirm. Nothing was charged.” (inside step 4, which D-6743 lets T567 change).

**1. BLOCKER, kind 5 (budget).**
- Evidence: `kit/prompts/T567.md:48` “Size budget: at most 4 owned files”, with 300 changed lines. The new served test must reach a real Confirm press (Stripe fake, signed-in owner, quoted pick). Every served Confirm suite the acceptance names spends more than twice that on setup before its first test:
  - `app/server/tests/confirm_route.rs:693` “#[sqlx::test(migrator = "MIGRATOR")]” (file 1,119 lines)
  - `app/server/tests/confirm_press_ended.rs:710` (870 lines), `app/server/tests/confirm_press_moves.rs:726` (890 lines), `app/server/tests/confirm_code_pick_binding.rs:693` (1,024 lines)
- `app/server/tests/` has no common helper module, so the setup can't be imported. No ahead-written draft exists for `confirm_first_authorization.rs`, so D-6239's copied-draft exemption doesn't apply.
- Why it breaks: five required cases plus about 690 lines of setup, plus the `confirm_pay.rs` change and the J3 step rewrite, is far over 300. The worker stops on budget. (This is measured from existing setup, not guessed from future code, so it stays a BLOCKER.)
- Smallest plan fix: raise T567's line budget to 1,000, or have the overseer write `confirm_first_authorization.rs` ahead as a draft so D-6239 exempts it (as was done for T901).

**2. MINOR, kind 5 (unreachable coverage wording; was RED in the group audit).**
- Evidence: `kit/prompts/T567.md:11` “payments and portals money branch coverage at least 95%”. The floor for the portals money file is `tests/coverage_floor.json:34` “"app/portals/src/confirm_pay.rs": 70.0,” and it measures `tests/coverage_floor.json:71` “"app/portals/src/confirm_pay.rs": 72.72727272727273,”. `tests/coverage_floor.json:6` “"app/payments/": 95.0,” already holds.
- Why it matters: Ci judges the floors file, so no test goes red (hence MINOR, not RED). But 95% on a 2,637-line file at 72.7% is out of reach, and a reviewer reading the acceptance literally holds it. The goal itself says coverage "stays" at or above 95%, which matches the floors file.
- Smallest plan fix: reword to "`app/payments/` stays at or above 95% and `app/portals/src/confirm_pay.rs` at or above its floor (70.0)".

**3. MINOR, kind 5 (wording T567 can't obey).**
- Evidence: `kit/prompts/T567.md:9` says “do not seed authorization rows in any test”, but the unowned J3 helper does: `tests/e2e/keyed.ts:249` “psql(`INSERT INTO payments.card_authorization (business_id, version, text, accepted_at)” (called from `tests/e2e/j3.ts:218`).
- Smallest plan fix: "do not seed authorization rows in `confirm_first_authorization.rs`".

Note for the worker: a paid press with the save-card box ticked writes a second row through `save_card` (`app/payments/src/service.rs:156`), so the "exactly one row" case must press without saving the card.

## T568 (PICK-045 "Done" text after a quote-page pick): GAPS (1 RED, 2 MINOR)

D-6737's earlier gap is fixed in owned files (new keys in `en.json`/`es.json`, email path in `update_emails.rs`). Depends on T863 not yet built (`migrations/0222_picks_code_email.sql`).

**1. RED, kind 2 (unowned test asserts the old count).**
- Evidence: `app/server/tests/confirm_route.rs:944` “assert_eq!(naming(&queued, TEXT_KIND, p.pick), 1, "her PICK-046 text");”. The fixture picks through the choke point: `app/server/tests/confirm_route.rs:576` “let made = page_pick(&mut tx, (job, false), 1, Actor::System, now()).await;” on a non-emergency job (`app/server/tests/confirm_route.rs:405` “emergency: false,”). `naming` counts every task whose payload contains the pick ID: `app/server/tests/confirm_route.rs:632` “let named = |t: &&Claimed| t.kind == kind && t.payload.to_string().contains(&pick);”.
- Why it breaks: T568 queues `page_pick_done` in picks behind `page_pick`, with the pick ID in `values` (as `app/picks/src/pick_ended.rs:239` “let payload = json!({"job": job, "version": row.version,”). Nothing claims tasks before line 944, so the count becomes 2. T567's acceptance also needs `confirm_route` green.
- Smallest plan fix: T568 also owns `app/server/tests/confirm_route.rs`, solely to filter the count at :944 to `payload["template"] == "pick_lapsed"`. Its earlier owners (T261, T767, T813, T999) are all ancestors of T568, so no ordering change. The other 52 pick-calling test files were checked; they filter by kind plus top-level `pick` or by template.

**2. MINOR, kind 5 (budget risk; was BLOCKER in the group audit).**
- Evidence: `kit/prompts/T568.md:53` “Size budget: at most 9 owned files”, with 450 changed lines. The smallest comparable served pick suites spend about 300 lines on setup: `app/server/tests/release_contact_choice.rs:299`, `app/server/tests/text_pick_route.rs:303`, `app/server/tests/opted_out_pick_route.rs:316` (first `#[sqlx::test]`).
- Why it's only MINOR: the comparable setups fit inside 450; the overrun depends on how many production lines six files take, which can't be measured beforehand. It is still tight: six cases with worker and opt-out-before-worker setup, plus the choke-point queue, the waiting-pick helper, `job_texts`, a new `update_emails` function and three array bumps.
- Smallest plan fix (optional): raise to 700, or write the test ahead as a draft so D-6239 exempts it.

**3. MINOR, kind 5 (scope wording).**
- Evidence: the choke point is also reached by the PICK-047 backup move, `app/picks/src/backup_choice.rs:265` “Some(n) => match page_pick(tx, (job, false), n, actor, at).await? {”, and by the opted-out YES, `app/picks/src/email_code.rs:229` “match bound_pick(tx, (job, paused), quote, actor, at).await? {”, while the goal says "The text-reply path is unchanged".
- Smallest plan fix: "queue only for the quote-page code step in `pick_flow` (`Actor::Homeowner`); a backup move and an opted-out YES queue nothing".

## T901 (web chat age stop marker, retry from WIP): GAPS (3 MINOR)

Can't tell whether `claude/wip/T901-a1` still exists or fits 500 counted lines (the snapshot is not a git repo). Migration 0223 is free and the order rule holds (0224/0225 belong to non-ancestors). Every `forget_session` caller and every test asserting the deleted session row is owned.

1. **MINOR, kind 5 (stale goal anchors).** `kit/prompts/T901.md:9` cites web_chat.rs lines 576, 585, 622, 680 and 495. Now: `screen` `app/intake/src/web_chat.rs:586`, the age branch `app/intake/src/web_chat.rs:595` “if age_stop(words).is_some() {”, `send_code` `app/intake/src/web_chat.rs:632`, `check_code` `app/intake/src/web_chat.rs:692`, `forget_session` `app/intake/src/web_chat.rs:501` (in-file caller `app/intake/src/web_chat.rs:897`), TD-CON-36 test `app/server/tests/web_chat_stops.rs:568`, TD-INT-43 test `app/server/tests/web_chat_after_code.rs:481`. Fix: update the anchors.
2. **MINOR, kind 5 (stale acceptance).** `kit/prompts/T901.md:11` “only the TD-CON-36 session assertion at `:559` changes”; it is now `app/server/tests/web_chat_stops.rs:611` “assert_eq!(count(&pool, &session).await, 0, "the session row deleted");”. `web_dispatch_zip` has 18 tests (18th at `tests/integration/tests/web_dispatch_zip.rs:947`), and D-6731 says `web_age_bar` is 52/52. Fix: 611, "18/18", "52/52".
3. **MINOR, kind 5 (two test commands).** The acceptance says `-p askhava-server --test web_age_bar`; the file is in `tests/integration/` and "Run your tests" says `kit/prompts/T901.md:112` “cargo test -p askhava-integration --test web_age_bar”. Fix: use `-p askhava-integration` in both.

## T971 (stage 5 cleanup, all crates but server): CLEAR
Checked ordering across all 946 tasks (no unordered `app/` owner), the `night_count`, `plan_release` and help-request reader claims (all true on the snapshot), and the `Cargo.lock` wording (T966 owns it). Depends on T532, T533, T548, T823, T852, T853, T901, T906 not yet built. Can't tell: the cited `docs/build-readiness.md`, `scripts/check_duplicates.py`, `kit/layers.json` (absent).

## T972 (stage 5 cleanup, server): CLEAR
Checked: deps T971 and T966; every other owner of a server path is an ancestor or descendant; the prompt matches T971's except scope. Can't tell: `scripts/check_duplicates.py` output (absent).

---

# Stage 6

## T569 (served sign-up asks "Where did you hear about Laftly?" and carries `g`): GAPS (1 BLOCKER, 1 MINOR)

The prompt anchor is right (`app/server/src/business_signup.rs:1493` “g_code: None,”). The registry check depends on T981 not yet built.

**1. BLOCKER, kind 1 (the view struct is in an unowned file).**
- Evidence: the page is rendered by portals from `Parts` and `Screen`: `app/server/src/business_signup.rs:901` “sealed_signup_page(screen, &parts, &self.secret).ok()”. The view `app/portals/src/business_signup.rs:777` “struct SignupView<'a> {”, `app/portals/src/business_signup.rs:756` “pub struct Parts<'a> {” and `app/portals/src/business_signup.rs:402` “pub struct Entered<'a> {” have no field for a `g` value or a chosen answer, and the form posts to a fixed route: `app/portals/templates/business_signup.html:42` “<form method="post" action="{{ crate::business_signup::SIGNUP_FORM_ROUTE }}" id="signup-form" novalidate>”.
- Why it breaks: a hidden `g` field (and keeping the answer on a refused post) needs a view field in `app/portals/src/business_signup.rs`, which T569 doesn't own. Its owners are all stage 4/5, so adding it needs no new deps.
- Smallest plan fix: T569 also owns `app/portals/src/business_signup.rs` (files 4 → 5), solely to add `Entered` fields for `g` and the answer (callers use `..Entered::default()`; a new `Parts` field would break `tests/integration/tests/business_consent_wiring.rs:277` “let parts = Parts {”). Or let `g` ride in the server session instead of a hidden field.

**2. MINOR, kind 5.** `kit/prompts/T569.md:9` lists "the page passes Ally" among the Rust test's cases; Ally is not a `cargo test`. Fix: drop it there (the acceptance already requires Ally).

Worker note: a malformed `g` is refused by `app/businesses/src/signup.rs:188` “return Err(SignupError::BadSourceCode);” with no field message, so the served GET should drop a malformed `g` before the hidden field.

## T792 (night hold reads the real emergency flag and recipient zones): GAPS (1 MINOR)
**MINOR, kind 5 (stale anchors)** in `kit/prompts/T792.md:9`: `SendChecks` is now `app/messaging/src/business_notices.rs:117`, `parse` `app/messaging/src/business_notices.rs:301`, `business_notice` `app/messaging/src/business_notices.rs:657`, `run_business_notice` `app/messaging/src/business_notices.rs:704`, `NoticeChecks` `app/server/src/lib.rs:2647`, `NoBusiness` `app/messaging/src/outbox_sender.rs:129`, the reminder assertion `tests/integration/tests/confirm_reminders_sent.rs:116`. Fix: update anchors. Checked: unowned `business_notice` callers keep compiling if its signature is unchanged; `SendChecks` fakes keep the default method; ownership chain T735 → T792 → T793 is ordered.

## T793 (quiet flag on business-notice emails): CLEAR
Checked `drain_one` anchor (`app/messaging/src/email_due.rs:238`), migration 0233 order, explicit-column email inserts in tests, `LeasedEmail` built only in owned `models.rs`. Worker traps: `drain_one` is already 50 lines (helper needed), and no `email` in the column name (`tests/integration/tests/vault.rs:84`).

## T797 (stale refund answers never overwrite): CLEAR
Checked anchors in `reconcile.rs`/`refunds.rs`, every `matched()` assertion (all on runs with no failed charge), guarded updates, ordering T380 → T797 → T984. Depends on T796 and T380 not yet built.

## T984 (owner refund authorization inside the payment claim): GAPS (1 MINOR)
**MINOR, kind 5.** `kit/prompts/T984.md:11` requires a verbatim copy into the only owned test file and also "a separate test" of recovery and a post-`Rule` press, and calls any unowned file a PLAN GAP. Fix: "the two extra cases may be appended after the verbatim copy in `tests/integration/tests/owner_o04_refund_audit.rs`". Checked: the draft patch touches only owned files; O03 depends on T983 not yet built.

## T821 (5-year purge drops an old START and its help rows): GAPS (1 BLOCKER, 1 MINOR)

**1. BLOCKER, kind 6 (one migration touches two schemas).**
- Evidence: `kit/prompts/T821.md:9` “The same migration adds a `SECURITY DEFINER` function `ops.forget_help_of_contact(uuid)`” next to the `messaging.purge_expired_optout_events` replacement. The migration test gives each file one module from its header and flags every other schema: `tests/integration/tests/architecture_migrations.rs:295` “out.push(format!("{at}: `{s}.` names another module's schema"));”. The only exemption list covers one call in 0196: `tests/integration/tests/architecture_migrations.rs:76` “const CROSS_SCHEMA_CALLS: [(&str, &str, &str); 1] = [”.
- Why it breaks: whichever header 0235 gets, the other schema is foreign, so Ci fails; the fix needs a second (unowned) migration file.
- Smallest plan fix: 0235 (header `-- messaging (T821)`) keeps only the purge replacement; T821 also owns `migrations/0240_ops_help_forget.sql` (header `-- ops (T821)`); files 4 → 5. 0240 is free (highest reserved is T988's 0239) and no ancestor holds a higher number.

**2. MINOR, kind 5.** `kit/prompts/T821.md:9` deletes rows in “T742's `0226` table”, but T742's migration (now 0231) only replaces a check and creates no table; the only referencing table is `migrations/0194_help_requests.sql:27` “request_id uuid NOT NULL REFERENCES ops.help_request (id),”. Fix: drop "and T742's `0226` table".

## T825 (Spanish trade names): GAPS (1 BLOCKER, 2 MINOR)

**1. BLOCKER, kind 1 (unowned caller).**
- Evidence: `app/intake/src/web_dispatch.rs:897` “let trade = crate::matching::trade_label(category);” feeds `app/intake/src/web_dispatch.rs:909` “let sms = render(CARDS_OUT_TEMPLATE, language, on, &base)” and the two web emails (`app/intake/src/web_dispatch.rs:935`, `app/intake/src/web_dispatch.rs:940`). Acceptance: `kit/prompts/T825.md:11` “no Spanish homeowner text carries an English trade or category name”.
- Why it breaks: `web_dispatch.rs` is owned only by ancestors, so Spanish web-chat texts keep the English trade and the acceptance is false.
- Smallest plan fix: add `app/intake/src/web_dispatch.rs` to T825's owns (files 8 → 9), or narrow the acceptance to the texts the goal lists and log the web path in `docs/for-casey-review.md`.

**2. MINOR, kind 5 (stale anchors).** `trade_label` is at `app/intake/src/matching.rs:281`; two-jobs `app/intake/src/order_dispatch.rs:772`; routing `app/intake/src/routing.rs:677`; `offer_choice` `app/intake/src/service.rs:1133`; `request_out` `app/intake/src/cards_out.rs:674`; `job_card_notice` `app/messaging/src/business_notices.rs:69`. Fix: refresh or locate by name.

**3. MINOR, kind 4.** Unowned catalog fixtures have no Spanish name (`app/catalog/src/tests/loader.rs:8`, `tests/integration/tests/catalog_settings.rs:242`). Fix: state `name_es` is optional (`#[serde(default)]`, English fallback). Can't tell whether `scripts/check_catalog.py` accepts the key (absent).

## T900 (card notice IDs only): GAPS (4 MINOR)
Depends on T379, T678, T792, T793 not yet built; anchors will move again.
1. **MINOR, kind 1.** The new method goes on `app/messaging/src/business_notices.rs:117` “pub trait SendChecks: Send + Sync {” "as `may_text` and `accept_by` are" (required methods). Unowned impls: `app/messaging/src/outbox_sender.rs:131` “impl SendChecks for NoBusiness {”, `tests/integration/tests/left_business_notice_gates.rs:322`, `tests/integration/tests/text_send_path_review.rs:203`. Fix: give it a default body, like `app/messaging/src/business_notices.rs:139` “fn pick_email(” (plan-wide rule in crosscheck).
2. **MINOR, kind 5.** Stale anchors: `run_business_notice` `app/messaging/src/business_notices.rs:704`, `NoticeChecks` `app/server/src/lib.rs:2647` (prompt's 2537 is a doc line).
3. **MINOR, kind 5.** "card-sending status" (`kit/prompts/T900.md:11`) is undefined; nearest is `app/jobs/src/status.rs:170` “pub const fn takes_late_cards(self) -> bool {”. Fix: name the status set.
4. **MINOR, kind 5.** Send-time rebuild inputs differ: `app/intake/src/cards_out.rs:620` “prefers_spanish: language == "es",” vs `app/quotes/src/late_cards.rs:203` “prefers_spanish: false,”. Fix: say which inputs the rebuild uses.

## T960 (reminder and HOLD/Away/BUSY vectors): GAPS (1 BLOCKER; was RED in the group audit)
Its e2e files depend on T222, T851, T959, T853, T533, T967 not yet built.

**BLOCKER, kind 4 (no delivered Hold/Away/Busy link exists).**
- Evidence: `kit/prompts/T960.md:9` “Never mint token or infer from a route alone.” Production mints only Quote/Confirm/Approve links: `app/server/src/lib.rs:2049` “DigestLink::Confirm(pick) => (ActionKind::Confirm, pick),”, `app/server/src/lib.rs:2732` “kind: ActionKind::Confirm,”, `app/server/src/lib.rs:3158` “kind: ActionKind::Approve,”. The Hold/Away/Busy handlers exist (`app/server/src/action_links.rs:589` “ActionKind::Hold => hold_post(links, (object, token)).await,”) but nothing sends a link to them, and rg found no portal route that sets Away or Busy.
- Why it breaks: the vectors can't be driven from a delivered URL. A producer needs a mint in `app/server/src/lib.rs` beyond composition registration (it is a common path only for registrations) and an email template key; the goal says any other path needs an explicit plan change, so the worker stops.
- Smallest plan fix: name the producer: T960 adds Hold/Away/Busy links to business-notice emails only, owning the needed `NoticeChecks` lines in `app/server/src/lib.rs` and the template keys in `app/messaging/templates/en.json`/`es.json`; or drop those vectors and log them. Can't tell which vectors the D-6333 residual log lists (`docs/decisions.md` absent).

## T961 (first-turn ordering): CLEAR
Checked owners of the three e2e files (T222, T960 before it) and the outbox order (`app/messaging/src/models.rs:420`). Enqueue order among equal timestamps isn't stored; the acceptance's "No inaccessible observation claimed" covers that.

## T962 (portal fallback link): GAPS (2 BLOCKER)
J4 files depend on T119 not yet built.

**1. BLOCKER, kind 1 (no reader of the portal notice).**
- Evidence: `migrations/0089_messaging_retries_email.sql:60` “CREATE TABLE messaging.portal_notice (” is only written (`app/messaging/src/models.rs:1204` “pub(crate) async fn insert_portal_notice(”) and deleted (`app/messaging/src/consent_purge.rs:147`). Goal: `kit/prompts/T962.md:9` “Use actual worker-created portal notice”.
- Why it breaks: portals can't read `messaging.portal_notice` (cross-schema) and no `messaging::api` reader exists; every messaging file is unowned.
- Smallest plan fix: T962 also owns a new `app/messaging/src/portal_notice.rs` reader (exported through the common `api.rs`), or a predecessor adds it.

**2. BLOCKER, kind 1 (the quote link needs the ID secret).**
- Evidence: the link builder is crate-private, `app/intake/src/replies.rs:744` “pub(crate) async fn quote_link(”. The portal read gets no secret: `app/server/src/homeowner_portal.rs:469` “match HomeFacts::read(&mut db, &hooks.vault, proof, spanish).await {”, though one is in scope at `app/server/src/homeowner_portal.rs:395` “let keys = (&hooks.vault, verify.as_ref(), &hooks.id_secret);”.
- Smallest plan fix: add `app/server/src/homeowner_portal.rs` to T962's owns, solely to pass `id_secret` into the read, and issue the token in owned portals code through `askhava_jobs::api::quote_token::issue` (as `app/intake/src/replies.rs:47` “use askhava_jobs::api::quote_token::issue;”).

## T942 (current quote eligibility): GAPS (1 BLOCKER, 1 RED, 2 MINOR)
Scratch run on 739961b (with the compile caveat above): GATEC2 q02 4 failed / 2 ok, q03 4 ok / 1 failed, the intended reds.

**1. BLOCKER, kind 1 (auto-confirm charges with no recheck).**
- Evidence: `app/picks/src/auto_confirm.rs:247` “pub async fn auto_confirm(” reaches `app/picks/src/auto_confirm.rs:280` “let outcome = charge_off_session(pool, stripe, secret, &charge, at)” with no account, licence or class check in `app/picks/src/auto_confirm.rs:58` “pub struct AutoFacts {”. The goal covers Confirm "including retry, backup promotion and auto-confirm" and `kit/tasks.json:65117` says “Exercise page/text/backup/auto-confirm through common admission, not just the helper.”
- Why it breaks: `auto_confirm.rs` is owned by T209 and T689 (ancestors); T942 can't add the recheck before the off-session charge.
- Smallest plan fix: add `app/picks/src/auto_confirm.rs` to T942's owns (files 9 → 10), or reword so auto-confirm relies on the selection-time gate and log the gap.

**2. RED, kind 2 (pick fixtures have no account or licence data).**
- Evidence: bare business IDs, `tests/integration/tests/page_pick.rs:246` “Uuid::from_u128(0xb246 + n)” and `tests/integration/tests/backup_choice.rs:42` “Uuid::from_u128(0xb157 + n)”, on ROC trades (`tests/integration/tests/page_pick.rs:196` “trade: "plumbing",”), asserting a pick: `tests/integration/tests/page_pick.rs:301` “assert_eq!(first.len(), 1);”. rg finds 61 test files that call a pick entry point; 52 seed no licence check.
- Why it breaks: the goal's selection-time "current Active account ... ROC class/freshness" check refuses these, and they are unowned.
- Smallest plan fix: one owner for the fixture fix, see crosscheck §1 (proposed: a fixture task before T942, or T942 owns the files), or limit selection/submit refusals to stored contrary evidence and keep ROC freshness at Confirm (D-4897).

**3. MINOR, kind 5.** The acceptance names the GATEC2 q02 copy and a missing `TESTS-GATEC2/run-results-on-main.txt`, then says to copy the QJCL copies; reads list only QJCL (`kit/tasks.json:65075`). The QJCL q02 covered control fails in setup. Fix: GATEC2 q02 as the only source, add it to reads, drop the missing file.
**4. MINOR, kind 5.** `docs/handoff/drafts/TESTS-QJCL/run-results-on-main.txt:13` records the control failing on d808b92; on 739961b with GATEC2 it passes. Fix: cite the new result.

## T943 (live check at page, text and backup pick): GAPS (2 BLOCKER, 1 RED, 1 MINOR)
Depends on T942, T568, T978, T863, T689, T402, T382 not yet built.

**1. BLOCKER, kind 1 (text pick runs in unowned files).**
- Evidence: `app/intake/src/replies.rs:292` “&& let Some(done) = text_pick_reply(tx, secret, msg, (conversation, settings)).await?” runs inside the transaction opened at `app/intake/src/replies.rs:180` “let mut tx = db.begin().await.map_err(|_| IntakeError::Database)?;”; also `app/intake/src/service.rs:1669` and `app/picks/src/email_code.rs:229`. Goal (`kit/prompts/T943.md:9`): one lookup before commit, “no row lock over external HTTP”.
- Why it breaks: the lookup must move before :180 and a source must be threaded through `replies.rs`/`service.rs`; none are owned.
- Smallest plan fix: add `app/intake/src/replies.rs`, `app/intake/src/service.rs`, `app/picks/src/email_code.rs` to T943 and add T825 to its deps (T825 owns `service.rs` and is unordered with T943); or split the text vector into a follow-on task.

**2. BLOCKER, kind 1 (backup promotion runs under callers' locks).**
- Evidence: `app/picks/src/backup_choice.rs:265` runs on callers' transactions: `app/picks/src/confirm_reminders.rs:318` “backup_choice(tx, pick, paused, (actor, at)).await”, `app/picks/src/pick_ended.rs:109`, `app/picks/src/cant_take.rs:151`, `app/picks/src/business_left.rs:73`, `app/picks/src/handlers.rs:529`.
- Why it breaks: a lookup there holds row locks over HTTP; doing it first needs the caller files.
- Smallest plan fix: add those five files to T943 (or a follow-on), or rule that promotion uses a pre-step lookup outside the lock and name the file that queues it.

**3. RED, kind 2.** The same pick fixtures as T942 RED 2 (also `tests/integration/tests/backup_choice.rs:152`). Fix: crosscheck §1; T943 adds only a live source.
**4. MINOR, kind 5.** `kit/prompts/T943.md:11` “158 KB” for `app/server/src/lib.rs` (now 168,874 bytes). Fix: drop the size.

## T944 (accepted-quote receipt): CLEAR
Checked `AcceptedQuote` built only at `app/quotes/src/api.rs:565`, its other reader, the kept `accepted-quote-title`, the email assertion at `tests/integration/tests/accepted_quote_email.rs:405`. Depends on T942.

## T945 (retention holds hand-off, R01): GAPS (1 MINOR)
**MINOR, kind 5.** The draft cites old lib.rs lines (`docs/handoff/drafts/TESTS-RETENTION/retention_r01_hold_handoff.rs.txt:159`); the stage step is now `app/server/src/lib.rs:3331`. Fix: re-anchor or name `stage_step`. Can't tell how the complaint side reaches privacy (businesses may not call privacy, `docs/architecture.md:202`).

## T946 (explicit delete clears answers and property, R02): GAPS (1 MINOR)
**MINOR, kind 5.** Acceptance uses the IMPL-AE draft (`kit/prompts/T946.md:11`) but reads list the old copy (`kit/prompts/T946.md:56`). Fix: swap the reads entry and add `docs/handoff/drafts/IMPL-AE/run-results.md`.

## T947 (deletion generation fence): GAPS (2 BLOCKER, 2 MINOR)
Depends on T906, T945, T946, T977 not yet built.

**1. BLOCKER, kind 1 (E01 admission point is unowned).**
- Evidence: `app/privacy/src/scrub_context.rs:50` “let details = vault::read_audited(db, vault, gate, contact, &[Field::Name]).await?;” precedes `app/privacy/src/scrub_context.rs:67` “crate::conversation_email::capture(db, vault, contact, raw).await?;”.
- Why it breaks: the generation must be taken before the audited read (or the lock taken there); from owned `conversation_email.rs` a stale capture looks like a fresh one.
- Smallest plan fix: add `app/privacy/src/scrub_context.rs` (owners T862, T926 are built), files → 11.

**2. BLOCKER, kind 1 (production picture fetch precedes any privacy call).**
- Evidence: `app/intake/src/picture_text.rs:372` “let prepared = source.fetch(tail, DEFAULT_MIN_SHORT_SIDE).await;” then `app/intake/src/picture_text.rs:501` “let taken = source.store(db, job, prepared, now).await?;”. Goal: `kit/prompts/T947.md:9` “Capture generation at admission before asynchronous fetch/parse”.
- Smallest plan fix: add `app/intake/src/picture_text.rs`, or amend the goal to capture at the start of `store` with a recheck at commit.

**3. MINOR, kind 5.** `kit/prompts/T947.md:9` names `migrations/0231_privacy_deletion_generation.sql` (T742's number) and omits `fence_e02_literal.rs`; owns say 0237. Fix: regenerate with 0237 and E02.
**4. MINOR, kind 5.** Acceptance points at `IMPL-AB/fence_e01_lifecycle.rs.txt`; reads list the TESTS-FENCE copy (`kit/prompts/T947.md:62`). Fix: swap.

## T948 (request siblings before clearing contact, R05/R04): GAPS (2 MINOR)
1. **MINOR, kind 5.** `kit/prompts/T948.md:9` “R04 excluded pending a valid red test” while owns and commands include R04, and `run-results-r04.txt` doesn't exist (results are at `docs/handoff/drafts/IMPL-AE/run-results.md:9`). Fix: drop the exclusion, cite that file, add the R04 draft to reads.
2. **MINOR, kind 5.** The prompt's models.rs line 799 is now `app/intake/src/models.rs:902`. Fix: re-anchor.

## T949 (messaging replay hold, B01): CLEAR
Checked due/claim in owned `models.rs` (`app/messaging/src/models.rs:250`, `app/messaging/src/models.rs:409`), migration 0238 order, draft imports. Worker note: a hold table with a foreign key to `messaging.outbox` needs `ON DELETE CASCADE` (`app/messaging/src/consent_purge.rs:155`).

## T988 (owner expense submission ID and audit, O02): CLEAR
Checked every `ExpenseForm` caller is owned, the a11y seed's direct insert stays valid with nullable paired columns, payments → ops audit is allowed, migration 0239 above T949's 0238. Keep the owner ID a plain uuid (no cross-schema foreign key).

## T950 (web chat code-send caps, B02): GAPS (1 MINOR)
**MINOR, kind 4.** Each draft call opens a new session (`docs/handoff/drafts/TESTS-BSAC/bsac_b02_code_send_limits.rs.txt:237`), and ancestor T976 refuses the 11th session per IP (`kit/tasks.json:39991`), so the per-IP vectors pass without T950's cap. Fix: the 11th send must come from an admitted session (for example a new number), counted in `budget.lines`.

## T979 (Gate C assembled web chat proof): CLEAR
Checked the 36 original vectors are present, every W suite and T569's `g` path come from ancestors, `docs/decisions.md` is common. Can't tell whether 600 lines suffice (the goal already makes an overrun a pre-claim PLAN GAP).

## T989 (owner portal regression evidence): GAPS (1 BLOCKER)
**BLOCKER, kind 4 (the browser proof has no owned home).**
- Evidence: `kit/tasks.json:37517` requires “browser proof executed, not merely proposed”; T987 deferred it here (`kit/tasks.json:37384` “actual browser behavior remains a distinct proof.”); `kit/prompts/T989.md:9` “no assertion weakening or test edits in this task.” No e2e spec opens `/owner/digest`; the only browser visit is `tests/a11y/page_states.ts:632` “const OWNER_DIGEST_ROUTE = "/owner/digest";”.
- Why it breaks: T989 owns only `docs/reviews/owner-portal-regression-proof.md`; a new spec is unowned.
- Smallest plan fix: give T989 `tests/e2e/owner_digest_ack.spec.ts` (files 2) and say "no edits to existing tests"; or allow a recorded ad hoc browser run, or narrow "browser proof" to T987's header vectors plus the a11y GET.

## T951 (restore append-only inventory, B03): CLEAR
Checked the inventory and grant check are in owned `app/recovery/src/restore.rs` (`app/recovery/src/restore.rs:58`, `app/recovery/src/restore.rs:342`) and the planted cases match migrations. Can't tell: `scripts/bootstrap_roles.sql` (absent), and whether the "inventory pin" scans migrations (crosscheck §3).

## T952 (reject secrets in database command argv): CLEAR
Checked every caller of the three builders is owned, the unowned guard at `app/recovery/src/tests/service.rs:255` stays green, no new crate. Worker note: the draft's nested `if let` may trip clippy `collapsible_if`.

## T953 (cancel an unconfirmed intent after pick ends): GAPS (2 MINOR)
1. **MINOR, kind 1.** The cancel seam goes on `app/payments/src/charge.rs:67` “pub trait IntentStripe: PaymentsAdapter {” (31 unowned fakes) or `app/adapters/src/payments.rs:364` “pub trait PaymentsAdapter {” (65). Fix: provided default body, as `read_refund` (`app/adapters/src/payments.rs:418`); keep `open_intent`'s signature.
2. **MINOR, kind 5.** `kit/prompts/T953.md:11` cites a missing `TESTS-GATEC2/run-results-on-main.txt`; use `docs/handoff/drafts/IMPL-AE/run-results.md`.

## T991 (common accessible sign-in-needed 401 page): GAPS (1 BLOCKER, 2 MINOR)

**1. BLOCKER, kinds 1 and 5 (portals may not call site).**
- Evidence: `docs/architecture.md:242` “| 8 | `recovery`, `portals`, `site` |”; `docs/architecture.md:244` “Same-layer imports are allowed only where section 3's "Calls" column lists them (none today).”; `app/portals/src/tests/get_help_link.rs:50` “since `portals` may not call `site` (D-3890).” The draft has `confirm_pay.rs` call `askhava_site::api` (`docs/handoff/drafts/UI-DRAFTS/NOTES.md.txt:36`), and the acceptance makes any new dependency a PLAN GAP.
- Smallest plan fix: in `confirm_pay.rs`, render the common `sign_in_needed.html` through a portals-side Askama struct (portals already reads site templates: `app/portals/askama.toml:5` “dirs = ["templates", "../site/templates"]”); only server calls `site::api`.

2. **MINOR, kind 5.** The draft `lib.rs` lacks `app/site/src/lib.rs:14` “#![recursion_limit = "256"]”. Fix: apply the draft as an addition only.
3. **MINOR, kind 5.** Scope: `app/server/src/homeowner_portal.rs:277` and `app/portals/src/owner_step_up_page.rs:74` are other-realm raw 401 pages, unowned. Fix: "business realm only; those two stay".

## T992 (quote cards V6 polish): CLEAR
Checked the draft CSS is the current file plus a 76-line append (50,093 bytes, about 13.1 KB gzipped, under `tests/e2e/site_polish.spec.ts:5` limits) and its selectors match `app/portals/templates/quote_page.html:75`. Can't tell whether locally seeded structured/tier/Spanish states count as "new fixture files".

## T234 (war games harness): CLEAR
Checked owned files overlap no task; missing reads come from ancestors T129, T135, T136; test-control routes exist (`app/core/src/test_control.rs:227`). Can't tell: `.gitignore` (absent here).

## T297 (war games overload scenario): CLEAR
Checked T234 is a dep; `ASKHAVA_AI_BASE_URL`, the `budget` outcome and the AI client come from ancestors T298, T236, T299; stand-in fault headers exist (`tests/contract/test_stand_in_server.py:414`).
