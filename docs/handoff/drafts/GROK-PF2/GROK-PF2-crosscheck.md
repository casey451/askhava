# GROK-PF2 cross-check: issues that span several tasks

Snapshot `repo/` at main `bdec02a`. This file goes with `GROK-PF2.md`. Every `path:line` was checked by script (the file exists, the line is in range, and quotes are on their line and 25 words or fewer). Files not in the snapshot are named as such. All data is fake.

## C1. Predecessors that gate the first tasks (not on main, not among the 30)

- **T994** (a direct dependency of T222 and T851): the pick notice has no Confirm-link hook yet.
  - `app/messaging/src/business_notices.rs:79` — "pub trait SendChecks: Send + Sync {" (lines 79 to 97 hold only `may_text` and `accept_by`)
  - `app/messaging/templates/en.json:385` — "A homeowner picked your quote for job {job}. Accept by {time}. Can't take it: {cant_take}"
  - T222's M02/Q2 and T851's M02 need the original pick email's real Confirm link, so neither can start before T994 merges.
- **T545** (a direct dependency of T546, T823 and T906): its acceptance deletes `receive_chat_reply`, which is still here.
  - `app/intake/src/replies.rs:182` — "pub(crate) async fn receive_chat_reply("
- **T901** (a direct dependency of T823, T975 and T976): `migrations/` goes from `0221_intake_page_notice.sql` to `0224_portals_confirm_challenge.sql` with no `0223_*`, and `tests/integration/tests/web_age_bar.rs` is not in snapshot.
- **Reach:** a dependency script over `kit/tasks.json` shows every one of the 30 has at least one of these three among its transitive deps. T994 reaches 24 of them (all of the 30 except T546, T823, T906, T119, T539 and T548), and T545 reaches 25. So the 1st through 4th tasks in start order (T222, T546, T823, T851) and everything after them wait on these merges.
- Migration order is still fine: no ancestor of T863 (`0222`) or T901 (`0223`) owns a higher number, so the rule at `tests/integration/tests/architecture_migrations.rs:6` holds.

## C2. Sign-up cap allocation (reconciles groups 1 and 2)

**The cap:**
- `app/portals/src/limits.rs:50` — "pub const SIGNUPS_PER_IP: Limit = Limit::daily("portals.signups_per_ip", 5);"
- It is checked first on every sign-up form post:
  - `app/server/src/business_signup.rs:651` — "let admitted = admit_sign_up(&form.pool, ip, now).await;"
- Windows count on real time, not the app clock (`app/core/src/rate_limit.rs:338`), and every browser post comes from 127.0.0.1.

**Real form sign-ups counted from the specs and drafts in one e2e run:**

| Where | Project | Form sign-ups | Evidence |
|---|---|---|---|
| existing `business_signup_served.spec.ts` | main | 1 | `tests/e2e/business_signup_served.spec.ts:107` |
| existing `j2_business.spec.ts` (two tests, each `signUp`) | main | 2 | `tests/e2e/j2_business.spec.ts:44`, `tests/e2e/j2_business.spec.ts:66` |
| T851 J2 core (the decline flow reuses the same journey) | late | 1 | `docs/handoff/drafts/TESTS-13/j2_full.spec.ts.txt:8` |
| T853 J2 variants | late | 0 in the draft; the prompt allows up to 2 | `kit/prompts/T853.md:9` |
| T533 J2 web and email | late | 1 | `docs/handoff/drafts/TESTS-17/j1_j2_web_email.spec.ts.txt:271` |
| T968 J2 sentinel ("Real business sign-up") | late | 1 | `kit/prompts/T968.md:9` |
| T222, T852, T120, T969 | late | 0 | their drafts call no sign-up |
| **Total** | | **6 (up to 8 if T853 uses its two)** | cap 5 |

- Note that `tests/e2e/j2.ts:83`'s `signUp` posts the real form:
  - `tests/e2e/j2.ts:85` — "await page.goto(`${keyedUrl()}/b/signup`);"
- So group 1's idea of having T853 and T533 "seed through j2.ts" would still use the cap. Seeding without the cap means `tests/e2e/keyed.ts` SQL seeds, as `tests/e2e/keyed.ts:156` `seedPick` does.
- Group 1 counted main's 3 correctly, but it left T968 out. Group 2 counted T968 correctly. Both agree the run is over the cap once T968 lands.
- **Order of failure:** in start order, T851 (4 used) comes before T853 (a 5th and 6th if it uses two), then T533 and T968. With T853 at zero, the 6th sign-up (refused) is T968's.

**One allocation fix:**
- main keeps its 3, T851 gets 1, T533 gets 1, and T853 gets 0. T853's "At most two form sign-ups per run" becomes "no form sign-ups; other businesses come from the `keyed.ts` seeds", which its draft already follows.
- T968 gets the one exception to its "no shared rate-limit mutation" rule (`kit/prompts/T968.md:9`): at the start of its J2 run it deletes only the `portals.signups_per_ip:ip:127.0.0.1` bucket rows. This is the D-5998 pattern already used for two other per-IP buckets:
  - `tests/e2e/j1_homeowner.spec.ts:306` — "rows(`DELETE FROM core.rate_limit WHERE bucket IN"
- Log the change in `docs/decisions.md`. The bucket name follows:
  - `app/core/src/rate_limit.rs:198` — "format!("{scope}:ip:{ip}")"
- **Alternative,** if no rate-limit mutation is allowed at all: T968 reuses the business T851's journey signed up rather than signing up again. That changes T968's "Real business sign-up" clause.

**a11y suite (separate count):**
- `j2_keyboard` uses 3: one per width, at `tests/a11y/j2_keyboard.spec.ts:151`, with three widths at `tests/a11y/fixtures.ts:27`. T532's J2 keyboard run adds 1 (`docs/handoff/drafts/TESTS-16/j_full_keyboard.spec.ts.txt:153`), for 4 against the cap of 5. That is within T532's own "at most two" rule.
- **Can't tell:** whether CI runs the e2e and a11y suites against one database on the same Arizona day (no `.github/` or `runner/` in snapshot). If it does, the two counts add to 10 and the bucket clear above must also run before T532's J2.

## C3. The T119 knock-on (homeowner texts start sending)

T119 adds `ASKHAVA_HOMEOWNER_NUMBER` to `keyedEnv`. The worker starts with that environment:
- `tests/e2e/webserver.ts:302` — "start("worker", join(REPO_ROOT, "target", "debug", "worker"), [], keyed, "worker"),"
- The homeowner line is on by default once it has a number:
  - `app/server/src/lib.rs:2110` — "homeowner: Line::at_launch(LaunchChannel::Sms, number),"
- `mark_sent` then clears the body:
  - `app/messaging/src/models.rs:315` — "UPDATE messaging.outbox SET status = 'sent', provider_sid = $2, sent_at = now(), body = NULL"

| Spec or draft | Reads outbox `body` directly? | Result |
|---|---|---|
| `tests/e2e/intake_order_paths.spec.ts` (T676) | yes, at `tests/e2e/intake_order_paths.spec.ts:70` | **RED, T119-1** |
| `tests/e2e/web_chat.spec.ts` (T594 and others) | yes, at `tests/e2e/web_chat.spec.ts:159` | **RED, T119-2 (added by the combiner)** |
| `tests/e2e/j1_homeowner.spec.ts` | falls back to the carrier at `tests/e2e/j1_homeowner.spec.ts:96` | fine |
| T222 / T851 drafts (`j1_full.ts`, `j2_full.ts`) | fall back by message key at `docs/handoff/drafts/TESTS-13/j1_full.ts.txt:38-45` and `docs/handoff/drafts/TESTS-13/j2_full.ts.txt:37-44` | fine, no row |
| T120 J1 sentinel draft | falls back at `docs/handoff/drafts/TESTS-15/sentinel.spec.ts.txt:82-91` | fine, no row |
| T969 J3/J4 sentinel drafts and helper | read only `subject_ids` of sent rows (`docs/handoff/drafts/TESTS-23/sentinel_helpers.ts.txt:268`) | fine, no row |
| `tests/e2e/j3.ts` | counts `status = 'sending'` only (`tests/e2e/j3.ts:178`) | fine |
| T853 / T852 drafts | use T851's and T222's `messages()` helper | fine |
| T533 draft | counts rows only (`docs/handoff/drafts/TESTS-17/j1_j2_web_email.spec.ts.txt:111`) | fine |

- Group 2 listed `web_chat.spec.ts` as "texting off". Only its TD-CON-10 case suspends the number (`tests/e2e/web_chat.spec.ts:206`). The consent-body case at `tests/e2e/web_chat.spec.ts:159` runs with the line on, and the header's "The keyed binary runs no worker" (`tests/e2e/web_chat.spec.ts:8`) no longer matches `tests/e2e/webserver.ts:302`.
- **Fix:** T119 also owns the two specs, solely to read a NULL body through the stand-in by message key.

## C4. T785's migration number mismatch (not among the 30; a dependency of T795 and T796)
- `kit/tasks.json:54980` — "The new `migrations/0219_payments_dispute_due_optional.sql` drops `NOT NU"
- `kit/tasks.json:55003` — ""migrations/0232_payments_dispute_due_optional.sql","
- `migrations/0219_intake_emergency_warned_by.sql` already exists (T873).
- **Fix:** T785's goal says `0232`, matching its owns. T796's `0234` stays above T785's `0232` either way.

## C5. T967's helpers and the a11y project
- T967 owns the common journey helpers (`tests/e2e/j1_full.ts`, `tests/e2e/j2_full.ts`, `tests/e2e/keyed.ts`, `tests/e2e/j3.ts`, `tests/e2e/j4.ts`, `tests/e2e/webserver.ts`, `tests/e2e/playwright.config.ts`). It comes after their first owners (T222, T851, T119), so ownership is ordered.
- T532 (a11y), T852, T853 and T533 import those helpers but are not T967's deps. T967's guard is:
  - `kit/prompts/T967.md:11` — "old fixture defaults and full main/late E2E unchanged"
- That doesn't name the a11y `late` run of `tests/a11y/j_full_keyboard.spec.ts`, which uses the e2e `globalSetup` (`tests/a11y/playwright.config.ts:27`).
- Not a confirmed gap, because T967's overrides are optional with defaults kept. **Guard:** add "and the a11y `late` project" to that sentence.
- T967 must also add `sentinel*.spec.ts` to LATE (`tests/e2e/playwright.config.ts:23`) before T968, T969 or T120 runs; they all depend on T967.

## C6. T931 and T812 move T382's anchors
- T931 owns `app/portals/src/business_auth.rs` and `app/server/src/business_signin.rs`. T812 owns `app/portals/src/business_auth.rs`. Both are in T382's deps, so they land first.
- T382's line anchors (already stale, see T382-2) will move again. T382's prompt should search by name (`CODE_TRIES`, `notice_post`, `LINKS_PER_LIFE`, `SignInMail`) rather than by line.

## C7. T222's hvac seeding is reused by T532, T852 and T533
- T222 is an ancestor of T532, T852, T533, T967, T968, T969 and T120. T532's J1 keyboard rerun, T852's Spanish J1 and T533's web J1 call T222's exported J1 steps and its five-business hvac setup. So T222-1 (the single R-37 row in `tests/fixtures/license_source/roc:2`) blocks all four. Fix it once in T222.
- T852 also needs an active business that ticks `hvac_repair` (`app/businesses/src/active_count.rs:20`). If T222's cleanup retires its fixtures, T852 seeds its own.

## C8. Ordering and migrations: no new gaps
- **Files owned by two of the 30,** each with a transitive deps path:
  - `tests/e2e/j1_full.ts`: T222 → T967
  - `tests/e2e/j2_full.ts`: T851 → T967
  - `tests/e2e/j4.ts` and `tests/e2e/webserver.ts`: T119 → T967
  - `app/intake/src/replies.rs`: T823 → T906
  - `app/site/src/chat.rs`: T539 → T976
  - `app/server/src/chat_codes.rs`: T539 → T975 → T976
  - `app/intake/src/web_chat.rs`: T975 → T976
- 0 unordered pairs among the 30, and 0 against all 941 tasks for every owned file.
- No task in the 30 depends on a task that starts later in the list.
- **Migrations:** T975 `0226`, T976 `0227` and T796 `0234` are each used once across `kit/tasks.json` (as are T785 `0232` and T793 `0233`). The snapshot's newest file is `migrations/0225_licensing_full_class.sql`. T976 depends on T975, and T796 is above its ancestor T785. The ancestor rule has 0 violations over all tasks.
- **Related order facts:**
  - T958 (journey Sentry and AI-input capture) is a descendant of T968, T969 and T120, which is why their "logs/Sentry" wording fails (T968-1, T969-1).
  - T939 (SID identity) is a descendant of T975 (T975-1).
  - T646 (the owner of TD-SEC-74's test) is an ancestor of T976 (T976-1).
  - T906's IMPL-AV patch applies only after T823's `replies.rs` change, which the deps already order.

## C9. What the snapshot is missing
Not in snapshot: `stand_ins/`, `twin/`, `runner/`, `scripts/`, `sources/`, `.github/`, `.sqlx/`, `Cargo.lock`, `clippy.toml`, `package.json`, `tsconfig.json`, `BUILD_BRIEF.md`, `docs/catalog/`, `docs/brains/`, `docs/decisions.md`, `kit/prompts/TEMPLATE.md`, `docs/handoff/drafts/IMPL-AU3/`, `tests/e2e/j4.ts` (T119 creates it), and `tests/integration/tests/web_age_bar.rs` (T901 creates it).

What this leaves unchecked:
- T853's stand-in accept rule, read only through the contract tests.
- The hvac photo-ask count for T222.
- Whether NOTES.md is a common path yet (T437, `runner/verify.py`), for T546.
- `pg_dump` in the CI image, and whether e2e and a11y use one database (C2).
- T545's final `web_chat.rs`, for T546.
- The `.sqlx` entries for T796, and the 50-line threshold file. `Cargo.toml:80` names `clippy.toml`, which isn't in the snapshot.
- A fixture-phone overlap. The main-project spec `tests/e2e/web_chat_errors.spec.ts:19` draws a random number from 928-555-0190 to 0199, which includes the J1 sentinel canary (`docs/handoff/drafts/TESTS-15/sentinel.spec.ts.txt:18`, the TD-PRIV-02 literal). If a main run drew 0199 and stored a contact for it, the J1 sentinel's number would already belong to a homeowner. Whether those chats store a contact can't be told without a run. Guard: T120 and T967 confirm the canary is unused before the journey starts.
- Any full cargo or Playwright run.

These are snapshot gaps, not plan gaps. None is counted as a finding.
