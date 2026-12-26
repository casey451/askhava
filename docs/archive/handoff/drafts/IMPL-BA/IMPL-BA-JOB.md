# ChatGPT job IMPL-BA (T801): refresh the chat page's site and server half on T545's code

## Background

Laftly (Rust: Axum, Askama, SQLx, PostgreSQL 16) connects homeowners with local businesses. A homeowner can run her request in a web chat. The chat's intake half moved to "web dispatch": replies are shown on the page and no texts are sent. That move is task T545. T801 is the site and server half that comes after it.

- **The base is T545's finished code:** branch `claude/wip/T545-a1` at 69888c4, on main 3f7233e. `base/` holds every file this job needs at that commit.
- **T545's attempt 2 still to come** changes only a few test lines (`base/kit/prompts/T545.md`, its D-6689 paragraph). In `app/server/tests/web_chat_after_code.rs`, T545 replaces only the `contains("sink leaks")` check in two tests: `td_int_43_the_chat_answer_lands_on_her_vault_contact` and `td_ai_30_a_stated_name_is_removed_from_a_later_turn`. **Don't edit those two lines;** everything else in that file is yours to fix.
- **The task prompt** is `base/kit/prompts/T801.md` (goal, acceptance, owned files, decisions, TD rows). It wins over anything here.

## Your starting point

`base/docs/handoff/drafts/IMPL-AU3/T801-own-files.patch.txt` is an older draft of T801's own five files. It was made before the split, on an older base, so some hunks won't apply as-is. Re-place them on the base files; don't copy them blindly.

Its run results (`IMPL-AU3/run-results.md`):

- `home_request_box` 7/7, `web_chat_route` 4/4, `web_chat_stops` 7/7, `web_chat_photos` 68/68, and every `web_*` and `consent_*` suite green;
- red: `web_chat_after_code` 1/5.

## Do this

1. **Port T801's five owned files onto the base:**
   - `app/site/src/chat.rs`
   - `app/site/templates/request.html`
   - `app/server/src/chat_codes.rs`
   - `app/server/tests/web_chat_after_code.rs`
   - `tests/e2e/web_chat.spec.ts` (page hunks only)

   Keep everything T545 already did in `chat.rs` (its `ChatAnswer::Page` arm). The acceptance's behaviour:
   - with texting live, the chat opens no request and shows the number with the SMS disclosures;
   - outside live texting, the page shows the chat-run request's replies, with no text notice;
   - the TXT-041 line shows once on the page through the real code POST;
   - `/request/photos` stays unmounted (T539 mounts it later).
2. **Fix the `web_chat_after_code` setups.**
   - The TD-INT-43 tests re-ask ZIP 86403 because no business is eligible for it. Set one up through a served or API path, as `base/tests/integration/tests/web_dispatch_zip.rs` does. No raw SQL in `app/` files.
   - Also check the `ask` helper (line ~269). On T545's head it returns `Err(NoConsent)`: find out why and fix the fixture toward the spec.
3. **Add the D-6689 router-level test:**
   - Through the assembled router and this task's page render (`rendered_turn`, in the old draft's `chat.rs` and `chat_codes.rs` hunks), drive her request's card to its EDIT state.
   - Then send a later turn naming her vault name ("Maria Sample's sink leaks") and a stated name ("my name is Dana" earlier, then "Dana's sink leaks").
   - Assert that both turns' words are kept (`quotes.job_description`) with both names removed.
   - See `web_dispatch.rs`: `page_card_answer` (line ~792), `prepare_page_reply` (~773) and the render seam `web_dispatch_rendered` (~576).

## Rules

- Change only T801's owned files plus the shared paths its prompt names. A needed change elsewhere is `PLAN GAP: <file>:<line>` in NOTES, with the minimal lines.
- Never weaken a test. Correct a test only toward the spec, and never drop an assertion that a name is absent.
- No raw `sqlx::query*` and no cross-schema macros in any `app/` file, tests included (TD-SEC-10). Server tests use their file's existing helpers.
- Functions under 50 lines, no `unsafe`, no `#[allow]` without a reason, no commented-out code or TODOs. rustfmt style (edition 2024). Fake data only (555 numbers).
- Wording: never "commission", "vetted" or "best".
- You can't compile here: say "can't tell" in NOTES instead of guessing.

## Return

1. `T801.patch.txt`: one unified diff (`diff --git a/... b/...`) against the `base/` files. New files are diffs from `/dev/null`.
2. `NOTES.md.txt`: what changed per file, the tests added or changed (and why), any `PLAN GAP:`, and open questions.
