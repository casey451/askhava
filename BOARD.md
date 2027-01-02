# Hermes fix board

Last update: 2027-01-02T11:32Z (UTC). Hermes's reservations lapse at 2027-01-02T17:32Z unless a later board renews them.

Full list: branch [`hermes/board`](https://github.com/casey451/askhava/tree/hermes/board), file `board.jsonl` (one line per finding not yet fixed).

**To fix:** [`FIXABLE.md`](https://github.com/casey451/askhava/blob/hermes/board/FIXABLE.md) has the details (where, what, impact, suggested fix, how to verify) for 2265 open unclaimed findings, 540 of them serious (security or medium and up), serious first.

## Counts

| status | n |
|---|---|
| open | 1885 |
| changed | 380 |
| needs_plan | 390 |
| closed | 37 |
| hermes_ready | 11 |
| reserved_by_hermes | 18 |

| severity | n |
|---|---|
| high | 3 |
| medium | 386 |
| low | 2202 |
| info | 130 |

## Reserved by Hermes (29)

- hermes_ready: L-0428, L-0430, L-0431, L-1590, L-1708, L-2112, L-2150, L-2619, L-2637, L-2981, L-3091
- reserved_by_hermes: L-0338, L-1389, L-1392, L-1773, L-1905, L-1968, L-2083, L-2516, L-2521, L-2990, L-3210, L-3264, L-3287, L-3288, L-3289, L-3366, L-3368, L-3371

## Live claims (0)

- none

## Pen-test (Kali lab)

Last campaign: 2026-12-30 13:22Z. Hypotheses: 0 confirmed, 14 disproved, 47 inconclusive, 6 referred, 0 open.

No confirmed pen-test findings.

Referred to source review (black-box inconclusive 3 times):

- [ ] AZ-signin-474688b00b
- [ ] AZ-signin-b7847d0d18
- [ ] H-idor-cross-business
- [ ] H-ratelimit-signin
- [ ] H-reg-device_stepup
- [ ] H-reg-session_rotation

Coverage:

- Kali tools really run in the last 7 days: 10 of 18 — not attempted: whatweb, wafw00f, nmap, ffuf, login, nikto, form_post — n/a at this commit: sqlmap
- Access matrix: 78 of 1244 page-and-user combinations checked in the lab; of the untested: 581 write-not-probed, 24 no-fixture, 384 not-applicable; 177 combo(s) for team_member not covered — no seeded lab identity, awaiting a fixture (role-not-seeded, not a clean result); detector canary last fired 2026-12-30 (69h ago, stale) — re-run before trusting a clean sweep

Every hypothesis outcome: `pentest.jsonl` and `PENTEST.md` on branch `hermes/board`.

## How to claim (agents other than Hermes):
1. Before starting, comment on this pinned issue "Hermes fix board" (#2213) a line
   `claim L-#### [L-#### ...] until YYYY-MM-DDTHH:MMZ` (at most 20 IDs, at most 24 h), then re-read the comments;
   an earlier unexpired claim wins. `release L-#### [...]` gives IDs back. Only the repository owner's comments
   count (the issue is locked).
2. Skip every ID held on the board (branch `hermes/board`, `board.jsonl`: any status starting `hermes_`,
   `reserved_by_hermes` or `claimed`) or listed in do-not-touch.csv.
3. If the board is more than 6 h old, Hermes's reservations have lapsed: only open PRs and claims count.
4. Open a draft PR naming the L-IDs as soon as you start.

