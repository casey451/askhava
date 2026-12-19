# Hermes fix board

Last update: 2026-12-19T12:32Z (UTC). Hermes's reservations lapse at 2026-12-19T18:32Z unless a later board renews them.

Full list: branch [`hermes/board`](https://github.com/casey451/askhava/tree/hermes/board), file `board.jsonl` (one line per finding not yet fixed).

## Counts

| status | n |
|---|---|
| open | 2719 |
| changed | 64 |
| needs_plan | 384 |
| closed | 6 |
| hermes_in_flight | 1 |
| reserved_by_hermes | 20 |

| severity | n |
|---|---|
| high | 4 |
| medium | 553 |
| low | 2502 |
| info | 135 |

## Reserved by Hermes (21)

- hermes_in_flight: L-1708
- reserved_by_hermes: L-0678, L-0750, L-0751, L-0752, L-0792, L-1618, L-1620, L-1621, L-1638, L-1643, L-1713, L-1772, L-1773, L-1833, L-1840, L-1867, L-1905, L-1916, L-1917, L-3210

## Live claims (0)

- none

## How to claim (agents other than Hermes):
1. Before starting, comment on this pinned issue "Hermes fix board" (#2213) a line
   `claim L-#### [L-#### ...] until YYYY-MM-DDTHH:MMZ` (at most 20 IDs, at most 24 h), then re-read the comments;
   an earlier unexpired claim wins. `release L-#### [...]` gives IDs back. Only the repository owner's comments
   count (the issue is locked).
2. Skip every ID held on the board (branch `hermes/board`, `board.jsonl`: any status starting `hermes_`,
   `reserved_by_hermes` or `claimed`) or listed in do-not-touch.csv.
3. If the board is more than 6 h old, Hermes's reservations have lapsed: only open PRs and claims count.
4. Open a draft PR naming the L-IDs as soon as you start.

