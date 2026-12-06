# GROK-PF4 crosscheck: items that span several tasks

Snapshot: `main` 739961b. Anchors are full repo paths. Order means order by `deps` in `kit/tasks.json`, followed transitively. `.github/`, `scripts/` and `docs/decisions.md` aren't in the snapshot, so anything that rests on them is "can't tell".

## 1. T499's cited-line rule, T514 and T507 to T513

- **The rule.** `kit/prompts/T499.md:9` fails any backticked `path:N` cited anywhere in the tree whose text changes, "whose text at those lines differs from the base fails". That causes the T514-1 BLOCKER: T514 must rewrite workflow line 32, which `kit/tasks.json` cites.
- **T507 to T513** all depend on T499 and own only doc files plus their maps. For them, keeping cited lines stable is intended (`kit/prompts/T499.md:9` “keep IDs and cited lines stable”). One sharp edge outside the 13: T511 compacts `docs/test-design.md`, which has 18 backticked line citations in the tree. Removing any line above a cited line moves that line's text and fails the check. The T514 fix doesn't help T511, because `docs/test-design.md` is in T511's own map. T511 has to compact only below the cited lines, or the files that cite those lines have to be updated in the same PR, and T511 owns none of them.
- **One fix covers T514:** limit the comparison to the files the map names, or add an `allow_cited` list. Make it in T499's goal before T499 starts. Whether T511 needs its own sentence is worth a look when T511's prompt is next touched. That task isn't in this audit.

## 2. `consent_per_request.rs`: T740 first, T986 later

- **The test.** The test at `tests/integration/tests/consent_per_request.rs:363` asserts `EmailOnly` for a web-chat-only homeowner with no owner proof.
- **Owners.** T535, T856, T545 and T986 own the file. T986 depends on T740, so T986 can't repair anything T740 breaks inside T740's CI. Group 2 rated this a RED for T740, and group 3 cleared T986 because the call is in T986's owned file. Both readings are right on their own terms.
- **How they fit together.** T986's goal says "keep existing ... T740 email-only behavior" and "all original assertions unchanged". So the plan expects line 363 to stay true after T740. T740's draft keeps old signatures as wrappers (`docs/handoff/drafts/T740.md:46`). A wrapper that still refuses `EmailOnly` when no proof is given keeps the test green.
- **Verdict.** T740-2 is downgraded to MINOR, and the fix is one sentence in T740's goal. If Casey instead gives T740 the file and changes line 363, T986's "original assertions unchanged" has to mean T740's version of it. Add a note to T986's goal in that case.

## 3. Direct callers of `send_owner_reply`: can't tell, one guard

- **Today.** The only direct caller outside `owner_help.rs` is `tests/integration/tests/consent_per_request.rs:362`, which T986 owns. The route calls it at `app/portals/src/owner_help.rs:476`.
- **Can't tell.** T740's new or changed tests may call it directly: `app/portals/src/tests/help_form_reply.rs` and `tests/security/tests/owner_help_email_reply.rs`, which depend on T740, not yet built. If they do, T986's signature change (threading the owner actor) breaks files T986 doesn't own.
- **Guard.** T986's goal already says "Preserve existing public callers". Make it explicit: T986 adds the actor through a new function, or keeps the old signature as a wrapper, and T740's tests call through the route or the wrapper.

## 4. Migration numbers

| Task | File | Status |
|---|---|---|
| T977 (dep of T742, T785, T981) | 0228 | not built |
| T742 | 0231 (prompt and owns) | the draft says 0225, which is taken by `migrations/0225_licensing_full_class.sql` (T742-2) |
| T785 | 0232 (owns and acceptance) | the goal says 0219, which is taken by `migrations/0219_intake_emergency_warned_by.sql` (T785-2, from GROK-PF2) |

- **Ordering.** T742 and T785 have no deps order between them, and the numbers differ. `tests/integration/tests/architecture_migrations.rs:384` documents the rule: “tasks that may run in either order never fail”. Both are above T977's 0228, and both depend on T977. No clash, as long as both drafts and goals are corrected to 0231 and 0232. The highest file now is 0225.
- **Can't tell:** how a deployed database would take a lower number applied later. `tests/integration/tests/migrations.rs` tests edited and dirty histories only. Nothing is deployed before Gate C.

## 5. T761 and T942 on `confirm_moves.rs`

- **What group 2 flagged.** T761 floors `app/portals/src/confirm_moves.rs`. T942 changes that file, isn't built, and has no deps order with T761.
- **Rechecked: not a gap.** T761 owns only `tests/coverage_floor.json` and `tests/test_coverage_floor.py`, and T942 owns the source file, so the two own no file in common. If T761 lands first, T942 must keep the file at its floor, as every floored file's later owner must. If T942 lands first, T761 measures the newer file.
- **Optional.** If Casey wants the floor measured on T942's version, add T942 to T761's deps. That isn't needed for either task to pass.

## 6. Owner help files: T742, then T740, then T986

- **Ordering.** `app/ops/src/help_requests.rs` goes T742 then T986. `app/portals/src/owner_help.rs` goes T740 then T986. Both orders come from deps, and T740 depends on T742.
- **Function length.** `send_owner_reply` runs from `app/portals/src/owner_help.rs:183` to line 229, and both T740 and T986 grow it. Each should add helpers to stay under the 50-line limit (`Cargo.toml:82`).
- **Business-on-text replies (T740) are can't tell.** Ops keeps only the business ID (`app/ops/src/help_requests.rs:327`), and the T573 addressing they rely on can't be confirmed statically.

## 7. T977's registry grants and T981's owner writes

- **The tension.** T977's goal says the source-code registry has "privileged provisioning only". T981's acceptance has "authenticated fresh owner can create a valid opaque code" through the app. Existing migrations grant per table, for example `migrations/0163_businesses_service_area.sql:16` “GRANT SELECT, INSERT, UPDATE ON businesses.service_area TO askhava_app;”.
- **Can't tell.** If T977's 0228 grants the app role only SELECT, T981's owner write fails in production while tests that connect as a superuser still pass. T981 owns no migration. This depends on T977, not yet built.
- **Guard.** Before T977 starts, state in its goal whether the owner page counts as provisioning (grant INSERT and UPDATE to the app role), or give T981 a migration.

## 8. Other ordering checks

- **Owned-file overlaps among the 13**, all ordered by deps:
  - `app/server/src/inbound_text.rs`: T402 then T683.
  - `app/portals/src/owner_portal.rs`: T785, T981, T983, then T984.
  - `app/portals/src/api.rs`: T981, T986, then T988.
- **No owned file of the 13 has an unordered owner anywhere in the plan** (script over `kit/tasks.json`). Group 2's T761 and T942 item is covered in section 5.
- **Proposed new ownership** that makes no clash:
  - `tests/integration/tests/under_13_purge_sender.rs` (T680-1) has only T899 as an earlier owner, and T899 is a dep.
  - `tests/e2e/owner_reports_served.spec.ts` (T740-4) has only T305 as an earlier owner, and T305 is ordered before T740.
- **`docs/handoff/`** is T514's, but T514 moves only dated `20*.md` hand-offs, so the drafts T740 and T742 read are safe. If T514's scope ever covers `drafts/`, add T514 to their deps.
- **The GROK-PF2 sign-up cap** doesn't apply: none of the 13 adds an e2e form sign-up.
- **The served business sign-up drops `g` and heard-from** (`app/server/src/business_signup.rs:1493` “g_code: None,”). No queued task fixes it (T981-1). T979's "no unregistered attribution remains" check runs on that same served path.

## Decisions for Casey

1. **T683, which phones get the Confirm-and-pay link by text** (T683-1): A, main phone only; B, the main phone plus phones a non-owner role holder linked; C, a new task that records whose phone it is, with T683 waiting; or D, keep "linker" as the meaning and reword TD-PICK-69.
2. **T499 and T514, the scope of the cited-line check:** limit it to the map's own files (the smallest fix, in T499's goal), add an `allow_cited` list, or move the workflow line-32 comment edit out of T514.
3. **T959, LIC-036's text-to-form link:** cut it from T959's acceptance and log a residual, or give T959 `app/server/src/job_page_route.rs`.
4. **T740's test route and budget:** grant the D-2853 in-place exception for its `tests/security` files (T740-1). Then pick wrappers (budget.files 10) or ownership of `consent_per_request.rs` and `data_request_opted_out.rs` as well (budget.files 12, against 9 today).
5. **T977's registry grants against T981's owner writes:** say which role may insert codes before T977 starts.
