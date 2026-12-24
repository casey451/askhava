# Laftly fix lane: handoff, December 24, 2026, 4:15 pm Arizona time

Repository: `casey451/askhava`. Paused at Casey's request. Nothing of this lane is running and no auto-merge is on.
Everything unfinished is on GitHub under `claude/wip/duet/*` (that name starts no checks). Never merge a wip branch: copy it to a `claude/fix-...` branch first.

## The job
Casey, December 23: "Fix everything." Check every Hermes bug report and fix each real one, low severity too, before the paused build resumes. 283 of the checked reports were real; most are merged.

## Where `main` stands
Merged today by this lane: #2405, #2407, #2408, #2403, #2410, #2411. By the other session: #2409, #2406, #2387. `main` = 70f79a3ecd.

## 1. Open pull requests, in order
| PR | What | State |
|---|---|---|
| #2413 | payments, D-7656 | every main check green; shows "dirty" and an old Governance failure only because `main` moved. Its content already contains `main`: take `main` in, let Governance run, merge |
| #2412 | the other session: owner's authenticator secret, migration 0259 | theirs; leave it to them |
| #2416 | the other session: L-1877 L-1933 L-2356 L-2397 L-2429 L-2430 L-2437, D-7669, migration 0260 | theirs; sits on #2413 and #2412 |
| #2414 | site and web chat, D-7652 | reviewed; checks were running |
| #2415 | page reads, D-7660 | reviewed; sits on #2414; checks were running |

#2414 and #2415 must be put on the new `main` once the other session's two are in. Agree the order with them on issue #2213 first.

## 2. Unfinished branches (`claude/wip/duet/<name>`)
"From" is where the branch's own change starts. Move only `From..branch`, never from a merge-base with `main` (older branches carry other batches underneath).

| Name | Decision | From | Bugs | State |
|---|---|---|---|---|
| signup | D-7642 | bf0d32eae7 | L-3184 L-3442 L-3446 L-3451 L-3464 | content approved. Moved over conflicts (businesses/api.rs, portals/business_auth.rs, server/business_signup.rs): the move itself needs a review and tests |
| messaging | D-7649 | bf0d32eae7 | L-2060 L-2061 L-2098 L-2099 L-2194 L-2239 L-2254 L-2260 L-2334 L-2356 | approved, except the last fix (one SAFE reminder per hold also with two jobs): review it, run tests. L-2356 overlaps #2416 |
| licensing | D-7650 | bf0d32eae7 | L-0927 L-0928 L-0976 L-1974 L-1989 L-1995 L-2011 L-2016 L-2026 L-2520 L-2533 L-2537 L-2542 L-2544 L-2545 L-2548 L-2552 L-2562 | approved, except the last fix (an alert call that never got through must raise an alert): review it, run tests |
| core | D-7651 | be93c8247e | L-0802 L-0803 L-0880 L-0891 L-0893 L-0895 L-0896 L-2638 L-2651 L-2652 L-2654 L-3274 L-3277 L-3278 | second pass after a review; needs re-review and tests |
| calls | D-7653 | 69d0ea339b | L-0663 L-0767 L-2373 L-2383 L-2390 L-2397 L-2401 L-2403 L-2565 L-2582 L-2592 L-2670 L-2678 L-2685 | second pass and two rulings written, NEVER COMPILED; prompts stale; links.rs is 826 lines (limit 800). L-2397 overlaps #2416. Not yet on the line |
| portals-3 | D-7661 | bf0d32eae7 | L-0304 L-0308 L-0343 L-0346 L-0371 L-0372 L-0538, failed alerts, clock flakes | written; new code tests pass; "fails on the old code" not shown; no review |
| server-2 | D-7664 | bf0d32eae7 | L-1470 L-1493 L-1495 L-1560 L-3343 L-3413 | written; server tests were green, integration not finished; no review |
| picks | D-7665 | bf0d32eae7 | L-3104 L-3107 L-3113 L-3131 L-3149 L-3152 | written; tests not finished; no review |
| intake-2 | D-7666 | bf0d32eae7 | L-1623 L-1626 L-1630 L-1791 L-1796 L-1827 L-3433 L-1741 (and L-1877 L-1933) | written; not tested; no review. DROP L-1877 and L-1933: #2416 has them |
| indexes | D-7670 | be93c8247e | L-2658 L-1277 L-3311 L-3040, and the index part of L-3107 | six migration files only, badly numbered; renumber from the next free number |
| test-email-plan | D-7668 | be93c8247e | plan only | approved. Merge after licensing (it relies on D-7650) |
| ci-isolated | D-7654 | dc84a4b020 | workflow hardening | approved. Merge last: it makes the next merge run in full |
| line-tip | | | | this lane's tip: `main` plus #2413, #2414, #2415 |

While saving, I found deliberate test breaks left in messaging, core and intake-2 and removed them. Read each diff for another one before trusting it. The commits marked WIP bundle several bugs and must end as one clean commit per PR with the right `Plan-Change:` trailer.

## 3. Not started
Rulings for all of these are in RULINGS.md; don't ask Casey again.
- Alone, each with a migration: L-0620 (high, D-7671, payment intent key; see below), retention (D-7658: L-1177 L-1259 L-3301 L-1241 L-1282), L-1289 (D-7672), L-1932, L-2117, L-1948 if it needs one.
- Alone, no migration: L-2862, L-2868 (D-7657), L-3452, L-3379.
- Small, can share one PR per crate: L-2251, L-2467, L-3453.
- Leave: L-0238 (T939 owns it), L-0973 (T131, T382), L-3380 (no change), L-2191 (already fixed), the seven auto-confirm reports (T689, #2411).

L-0620: record that a create was started before calling Stripe (small new table keyed by the pick). If there is a mark but no intent and Stripe's key may have expired (24 hours), look the intent up by its metadata before creating one. Never two chargeable intents for a pick; no pick stuck for ever; no connection held during the call; a fee change is refused as today; lock order intent, limits, event, audit. `stand_ins/` is protected: keep a change there in its own commit.

Migration numbers: 0259 and 0260 belong to the other session. Take the next free one at merge time.
Decision numbers: reserve only with `python3 -m runner --reserve-decision --reason "TEXT"`. Never run a plain `python3 -m runner`.

## 4. How a batch gets in
1. Fix, one cause at a time, with a test seen failing first.
2. A fresh reviewer who did not write it reads the diff only. Fix what it finds.
3. Put it on the newest line tip as one commit. In `kit/`, take the line's version and work the line numbers out again; `docs/decisions.md` gains exactly one entry, last.
4. Run what the scripts `scans.sh` and `prepush.sh` run. Several failures today came from skipping this: source scans (`read_errors_not_absence`, `status_enums`, `startup_and_supply`), formatting, and tests that expect a text box without its leading line break (`>\n{words}</textarea>` is right since #2407).
5. Push as `claude/fix-...`, open the PR. Full checks take about 75 minutes. GitHub merges only a branch that contains the newest `main`; anything merged in between restarts the run, so agree the order on #2213.
6. If `main`'s content equals what the branch was built on, `git merge -s ours origin/main` keeps the finished checks valid. Never do that when it differs.
7. Merge with `gh api -X PUT repos/casey451/askhava/pulls/N/ccr/auto_merge -f merge_method=squash`. If that is refused where you run, use GitHub's own auto-merge (squash).
8. After each merge post `done L-....` on issue #2213.

Failures reported for a replaced commit are noise. "main already has a D-####" means: take `main` in again.

## 5. At the end
Compare the full list with the `done` posts, put the open legal points (retention periods) in `docs/for-casey-review.md`, and tell Casey. The build stays paused until he says "resume the build".
