# Hermes fix board

Last update: 2026-12-26T10:25Z (UTC). Hermes's reservations lapse at 2026-12-26T16:25Z unless a later board renews them.

Full list: branch [`hermes/board`](https://github.com/casey451/askhava/tree/hermes/board), file `board.jsonl` (one line per finding not yet fixed).

**To fix:** [`FIXABLE.md`](https://github.com/casey451/askhava/blob/hermes/board/FIXABLE.md) has the details (where, what, impact, suggested fix, how to verify) for 2344 open unclaimed findings, 553 of them serious (security or medium and up), serious first.

## Counts

| status | n |
|---|---|
| open | 2112 |
| changed | 232 |
| needs_plan | 390 |
| closed | 29 |
| hermes_in_flight | 1 |
| hermes_ready | 2 |
| reserved_by_hermes | 14 |

| severity | n |
|---|---|
| high | 3 |
| medium | 387 |
| low | 2253 |
| info | 137 |

## Reserved by Hermes (17)

- hermes_in_flight: L-2981
- hermes_ready: L-2112, L-2550
- reserved_by_hermes: L-0439, L-1392, L-1773, L-1905, L-2521, L-2990, L-3024, L-3076, L-3141, L-3165, L-3210, L-3264, L-3287, L-3371

## Live claims (0)

- none

## Pen-test (Kali lab)

Last campaign: 2026-12-26 10:10Z. Hypotheses: 0 confirmed, 2 disproved, 2 inconclusive, 0 referred, 0 open.

No confirmed pen-test findings.

Coverage:

- Kali tools used in the last 7 days: 16 of 18; not used: sqlmap, dalfox
- Access matrix: 78 of 1237 page-and-user combinations checked in the lab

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

