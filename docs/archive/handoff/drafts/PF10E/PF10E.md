# PF10E: pre-claim plan-gap audit of T975, T976 and T980

Audited against the live tree at `origin/main` 37414da (December 8, 2026), in a detached worktree, with `kit/state.json` from `origin/claude/kit-state`. Read-only. Nothing was committed or pushed.

Compile check: all six drafts (`webchat_w01` to `w06`) were copied unchanged into `tests/integration/tests/`. Then `SQLX_OFFLINE=true cargo check -p askhava-integration --tests` and `cargo clippy` on the six test targets with `-D warnings` were run. **Both exit 0, with no errors and no warnings in the drafts.** Local PostgreSQL was not answering, so the SQLx macros ran offline against `.sqlx/`. The drafts were not run. The copies went away when the worktree was removed. rustfmt has not been run: the drafts have long lines, and D-6239 allows rustfmt-only changes.

## Summary

| Task | Verdict | BLOCKER | RED | MINOR |
|---|---|---|---|---|
| T975 | GAPS | 0 | 0 | 3 |
| T976 | GAPS | 0 | 2 | 3 |
| T980 | GAPS | 0 | 1 | 0 |

Ordering (kind 3) is clear for all three:
- Every queued co-owner of their files comes after them: `web_chat.rs` T975 → T976 → T299, T977, T950; `chat_codes.rs` T975 → T976 → T950; `site/src/chat.rs` T976 → T980 → T635, T299, T977, T950; `site/src/api.rs` T976 → T991; `limits.rs` T976 → T950; `web_dispatch.rs` T975 → T825.
- Migrations: the highest on main is `0225_licensing_full_class.sql`, so T975's `0226` and T976's `0227` are the next free numbers. All other pending numbered migrations (0228–0241) belong to later tasks.
- T237, T238, T239 and T142, which own `migrations/` and `app/` wholesale, all come after.
- None of the 21 unfinished dependencies of T975 owns a file the drafts call. T971, T972 and T126 own `app/` broadly and could still change a signature; see "can't tell".

---

## T975: GAPS (3 MINOR)

### T975-1: MINOR, kind 5 (risk of kind 1)
- `kit/prompts/T975.md:9`: "store the SID that `send_code` returns on the challenge (a nullable column in this task's `0226` migration)"
- `app/intake/src/web_chat.rs:858-864`: intake's `send_code` returns `Result<bool, ChatError>`, not a SID. `app/intake/src/web_chat.rs:85-89`: `CodeStep::send` returns `impl Future<Output = Result<(), ChatError>>`.
- `app/server/src/chat_codes.rs:101`: `sent.map(|_| ()).map_err(|_| ChatError::CodeStep)` drops the adapter's SID (`app/adapters/src/verify.rs:79` returns `Result<String, AdapterError>`).
- **Why it breaks:** to get the SID into intake, a worker will most likely change `CodeStep::send`'s return type. That breaks compilation of 26 unowned `impl CodeStep for …` fakes, among them `tests/integration/tests/web_chat.rs:45`, `web_age_bar.rs:77/90/729`, `web_chat_photos.rs:61`, `guarded_enqueue.rs:37`, `app/server/tests/web_chat_stops.rs:72`, `app/server/tests/home_request_box.rs:527` and `app/intake/src/tests/page_timing_safety.rs:59`. That is a plan gap at the first compile. There is a path inside owned files, so this is not a BLOCKER.
- **Smallest plan fix:** in the T975 prompt, replace the sentence with: "carry the SID through a new `CodeStep` method with a default (for example `send_sid`, default: call `send` and return `None`), overridden only by `ChatCodes` in `chat_codes.rs`; never change the signature of `CodeStep::send` or `send_code`".

### T975-2: MINOR, kind 4/5
- `docs/handoff/drafts/TESTS-WEBCHAT/webchat_w02_try_reservation.rs.txt:72` (and `webchat_w03_challenge_lifecycle.rs.txt:72`): `async fn tries(db: &mut PgConnection) -> i32 { sqlx::query_scalar("SELECT wrong_tries FROM intake.web_chat_session")…`
- The goal (`kit/prompts/T975.md:9`) asks for "reserved tries" on a durable challenge through an additive migration. The handoff (`TESTS-WEBCHAT-HANDOFF.md`, W01/W02 bullet) says: "if the repair moves it to a challenge table, update only that observation". The prompt's adaptation clause covers only "signatures or fixtures changed upstream", and it also says "all assertions and controls remain".
- **Why it breaks:** if the worker keeps the reserved count in a new column, the W02 assertions (`assert_eq!(tries(…), 5)` at :114/:127/:138) and the W03 ones read a stale column. Changing `tries()` would then look like editing an assertion, and an honest worker stops to ask for a ruling.
- **Smallest plan fix:** one sentence in T975: "`tries()` in W02/W03 may read the authoritative reserved-try count if it is not `wrong_tries`; that query is plumbing".

### T975-3: MINOR, kind 4
- `webchat_w01_identity_race.rs.txt:148`: `sqlx::query("LOCK TABLE privacy.contact_index IN SHARE MODE")`, and :150 `_ = &mut sending => panic!("send did not block")`, :151 `…expect("check stalled")`.
- **Why it breaks:** `w01_send_paused_then_check` assumes B's send blocks on the vault index before it holds anything A's check needs. If T975's "claim send state conditionally before provider HTTP" takes the session or challenge row before the vault write, A's check stalls ("check stalled"). If the vault write moves after the claim, the send never blocks ("send did not block"). The handoff allows adapting the scheduling fixture ("If another lock becomes necessary after a fix, adapt the scheduling fixture without weakening identity invariants"), but the prompt doesn't say so.
- **Smallest plan fix:** add to T975: "W01's lock fixture (lines 136–155) may change which lock it holds and observes; `invariant()` and its assertion stay".

**Checked and clear for T975:**
- W01–W03 compile and pass clippy against today's `start_chat`, `chat_message`, `send_code(db, (&Vault, &C), key, number, now)`, `check_code(db, (secret, vault, c), key, (number, code), (ChatSettings, now))`, `chat_contact`, `find_by_phone` and `send_window`.
- Every unowned web-chat test I sampled sends and checks within 1–2 minutes (`at(2)`/`at(3)`, `at(6)`/`at(7)`, `at(12)`/`at(13)`, or `Timestamp::now()` on both), so the ten-minute life breaks none of them.
- `tests/integration/tests/web_chat.rs:607` expects `Checked::Wrong` for a check after the used challenge with no new send, which matches "keep existing … missing-code behavior".
- `app/server/tests/home_request_box.rs:561` (switch during Verify) counts rows, not columns.
- No unowned file writes `wrong_tries` or `code_sent_at` except `tests/integration/tests/age_stop_races.rs:976` (see "can't tell").
- Fake data: integration drafts use `928-555-0121`/`0122`, with no streets.

---

## T976: GAPS (2 RED, 3 MINOR)

### T976-1: RED, kind 2
- `app/server/tests/home_request_box.rs:647`: `start_chat(&mut db, &key, None, now).await.expect("session");` inside `verified_then_live` (:624). That function opens a cookie with `opened(&app, "/request")`, then creates and verifies the session for the fixed key `"0123…cdef"` through intake directly. It never posts it through the route.
- The tests then post on that key with the cookie and assert effects:
  - :704-705 `let page = live.say("STOP").await; assert!(page.text.contains("unsubscribed") && page.text.contains("Stop texts"));` (`t866_verified_stop_remains_reachable`, :701);
  - :757-762 `(1, 1, 0)` "closed, audited and purged" (`t866_live_verified_under_13_closes_and_purges`, :754);
  - :776-778 `assert!(page_warned(&mut db, live.request)…)` (`t866_live_verified_911_places_the_hold`, :771).
- `kit/prompts/T976.md:9`: "Missing proof/unknown or mismatched existing session refuses without effects", "Never transfer ownership on mismatch. Store digest only; unbound legacy route rows require fresh verification, no silent claim."
- **Why it breaks:** the row has no browser digest. The goal forbids claiming it on a later POST, so all three POSTs must be refused without effects and the three assertions fail. Owners: T593 and T866 (both DONE). T976 doesn't own the file.
- **Smallest plan fix:** T976 also owns `app/server/tests/home_request_box.rs`, solely so that `verified_then_live` (:624-672) first posts the chat's first message through `app` with `cookie`/`token` (binding the key), before its `start_chat`/`send_code`/`check_code`. The assertions stay unchanged.

### T976-2: RED, kind 2
- `tests/integration/tests/web_chat_photos.rs:1015`: `let (session, request, job) = step_nine(&mut pool.acquire().await.expect("db")).await;` inside `photo_kit` (:993). `step_nine` → `verified_as` creates the verified session through intake directly (:566 `let session = start_chat(db, &key, None, now).await.expect("session");`). The kit then posts `/request/photos` through `photo_guard` with a new browser cookie (:1011-1012).
- 17 tests use `photo_kit`. The success-path ones assert effects, for example `step9_upload_and_replay_same_photo` at :1140-1141: `let id = preview_id(&first); assert!(!id.is_nil());`.
- **Why it breaks:** the photo POST carries the chat key, and `photo_post` (`app/site/src/chat.rs:457`, owned by T976) reaches `photo_turn` (vault, storage and dispatch). The goal's "compare before lookup side effects, read/scrub, code, opt-out, vault or dispatch" and "unbound legacy route rows require fresh verification" refuse this unbound row, so every success-path photo test goes red. If the worker leaves `/request/photos` unguarded, the photo upload keeps a portable bearer, which is the W04 hole, and the security review will flag it. Owners: T996, T997, T859 and T539 (all DONE).
- **Smallest plan fix (pick one):**
  - (a) T976 also owns `tests/integration/tests/web_chat_photos.rs`, solely to bind `photo_kit`'s session to its browser (a first-message POST through the kit's `page` route before `step_nine`);
  - (b) the plan rules `/request/photos` out of T976 and records the photo bearer as an open W04 item for a named later task.

### T976-3: MINOR, kind 2/5 (GROK-PF2's T976-1 again; D-6693 didn't apply it)
- `app/server/tests/web_chat_client_ip.rs:193`: `assert!(eleventh.contains(REFUSED), "the eleventh was not refused");`, with `REFUSED` = "take new requests right now" (:36). `chat()` (:150-163) posts `message`, `number`, `code` in turn and keeps the **last** page.
- **Why it breaks:** with 10 new sessions per IP per hour, the 11th chat is refused at its first POST. Its `number` and `code` POSTs then hit an unknown key. Unknown-session errors fall through `turned` to `(Ask::Message, Some(FAILED))` (`app/site/src/chat.rs:699`), so the final page lacks REFUSED unless the worker maps it. This is fixable in owned files, but it costs a fix round.
- **Smallest plan fix:** one sentence in T976: "the new-session cap's refusal, and every later POST of that refused chat, shows the existing REFUSED notice, so TD-SEC-74 (`app/server/tests/web_chat_client_ip.rs:185`) stays unchanged".

### T976-4: MINOR, kind 5
- `kit/prompts/T976.md:114`: "Customer copy: none changed (this task owns no customer copy)", and :120 "If you find yourself writing words a homeowner or business reads, stop and report."
- **Why it breaks:** T976 adds four new refusals: cap, turn cap, mismatch or expiry, and live with no IP. `app/site/src/chat.rs` (owned) holds the page notices as constants (`FAILED` :247, the refusal at :243). Any new wording forces a stop.
- **Smallest plan fix:** say which existing notices to reuse: REFUSED for both caps and the live no-IP refusal, and a fresh start page with no notice for mismatch or expiry ("expiry starts a new chat"). Alternatively, give T976 the copy checks.

### T976-5: MINOR, kind 2 (trap)
- `app/server/tests/home_request_box.rs:471` `t866_live_hero_post_and_message_write_nothing` posts a first message `chat=0123…&step=message&words=parar` while texting is live, then asserts `counts(&pool).await == before` over the `intake`, `privacy`, `ai`, `messaging` and `jobs` schemas (:46, :510-513).
- **Why it breaks:** if T976 writes the binding (an `intake.web_chat_session` row or column) on the first admitted POST before the live check, this test goes red. Reserving permits in `core.rate_limit` is safe, because `core` isn't counted.
- **Smallest plan fix:** add to T976: "while texting is live (CON-025), the first POST binds and stores nothing in `intake`; reserve in `core.rate_limit` only".

**Checked and clear for T976:**
- W04/W05 compile and pass clippy against today's `ChatKeys` (required methods `secret`/`send`/`check`/`read`/`turn`), `chat_routes(pool, (env, intake), (scrub, Some(keys)))`, `ChatCsrf`, `ChatClientIp`, `ensure_pre_session`, `csrf_token` and `csrf_matches`.
- The pre-session cookie already has no Max-Age (`app/portals/src/session.rs:325`, `host_cookie(PRE_SESSION_COOKIE, &token, None)`), so no portals change is needed.
- `chat_routes`/`chat_photo_fixture` have no unowned callers outside `server`, except `web_chat_photos.rs` (T976-2).
- Server route tests that create through the route first stay bound: `web_chat_stops.rs` (`say(FIRST)` before `verify`, :404-407 and similar), `web_chat_route.rs` and `web_chat_after_code.rs`.
- No unowned server or integration test opens more than 10 chats on one IP, or on the shared no-IP bucket, in one test, apart from TD-SEC-74 (T976-3).
- e2e `main` project: about 7 new chats per run from 127.0.0.1 (`web_chat.spec.ts`: 5; `web_chat_errors.spec.ts`: 2; carry posts and GETs open none). That is under the cap of 10, with headroom for 3. a11y opens none. No spec goes past 10 pre-code turns.
- No alert-kind registry needs a new scope (`intake.requests_per_ip` appears only in `limits.rs`).

---

## T980: GAPS (1 RED)

### T980-1: RED, kind 2/5
- `app/server/tests/home_request_box.rs:250`: `let long = "a".repeat(WORDS_MAX_CHARS + 1);` then :258-262 `assert_eq!(chat_box(&cut.text), "a".repeat(WORDS_MAX_CHARS), "cut to the maximum");` (`t593_hero_post_stores_nothing_and_fills_the_chat_box`, :204).
- `kit/prompts/T980.md:9`: "on direct and home-carry POSTs; refuse over-limit input using the accessible error path, never silently truncate job intent … Never echo raw oversized input". `app/site/src/chat.rs:592-593` documents the current carry cut ("words carried from the home page are cut to it").
- **Why it breaks:** a 1,001-character carry must now be refused. The test passes only if the refusal also refills the box with the first 1,000 characters, and that is echoing oversized input, which the goal forbids. A worker following the goal makes this test fail. Owners: T593 and T866 (DONE). T980 doesn't own the file.
- **Smallest plan fix (pick one):**
  - (a) T980 also owns `app/server/tests/home_request_box.rs`, solely to change :250-262 to expect the refusal: error notice, empty chat box, no row;
  - (b) the plan rules that the carry refusal shows the error notice and refills the 1,000-character prefix, and the test stays as it is.

**Checked and clear for T980:**
- The W06 draft compiles and passes clippy.
- Its sizes fit the limits: `"café ".repeat(200)` is 1,000 scalars and 1,200 bytes, under 4,000; 8,000 characters encode to about 11 KB, under the 60 KiB its own guard checks.
- The notices are Rust constants in the owned `chat.rs`, so no `en.json`/`es.json` key is needed.
- `request.html` is owned, and T980's prompt already runs the customer-copy checks (:107, :113).
- No e2e or a11y spec posts more than 1,000 characters.
- `tests/integration/tests/web_chat_photos.rs:249` (`ordinary_request_keeps_64k_cap`) is refused at the server guard before the site, so it is unaffected.
- T635 (also `chat.rs`) comes after T980, and T990 (a dependency) is DONE.
- Budget is `lines: 250` (not 600). The copied W06 lines are excluded, so it's tight but not shown to overflow.

---

## Can't tell

- **T975: does "verified" now need a consumed challenge?** `tests/integration/tests/age_stop_races.rs:976` builds a verified session by raw `UPDATE intake.web_chat_session SET contact_id = $1, conversation_id = $2, verified_at = now(), code_sent_at = now()` and then drives `chat_raw_message`. It stays green only if T975 still treats `verified_at`/`contact_id` as the verified identity, and the design isn't fixed yet.
- **T975/T976 budgets.** 600 lines across a 1,434-line `web_chat.rs`, 837-line `chat_codes.rs` and 1,506-line `chat.rs` can't be judged before design. `dispatch` (`app/site/src/chat.rs:704-751`) is already about 48 lines, so the binding check must go elsewhere.
- **Signature churn before claim.** T971, T972 and T126 (pending dependencies of all three tasks; cleanup over `app/`) could change a signature the drafts use before claim. The drafts compile on 37414da.
- **New e2e chats from pending dependencies.** Journeys T532, T533, T852 and T853 and sentinels T967–T970 may add `main`-project web chats. The cap of 10 per IP per hour leaves about 3 spare on today's count. Late specs get a fresh database each (D-6860).
- **Draft run results.** The drafts were not run here (no PostgreSQL). `run-results-on-main.txt` records 3cb8aef, which is before T801 and later.
