# Second review of 774 earlier referrals

Reviewed against [main](https://github.com/casey451/askhava/tree/96a52a5b760a1a9e1c0393aad98321a47f13a1bd) on 2026-12-20T01:09:26Z. [First review](https://github.com/casey451/askhava/blob/cc3ae04677c1c948f530adae32799a9c8b735acf/docs/verified-issues/log.csv) · [Current verdicts](log.csv) · [Outstanding evidence](remaining.md)

| Hermes category | Valid | Already fixed | Not a bug | Duplicate | Unsure | Total |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Security | 0 | 41 | 91 | 6 | 308 | 446 |
| Other | 39 | 1 | 135 | 1 | 152 | 328 |
| Total | 39 | 42 | 226 | 7 | 460 | 774 |

Security referrals were compared with documented safeguards, decisions and existing corrections. Other categories also include sensitive policy questions. No tests or security probes were run. A duplicate can share an unresolved parent. A dismissal applies to the reported scope only.

For example, D-2302 permits the same business to be picked again for the same job under the waiver in L-0750. Conversely, the address format in L-2102 cannot establish mailbox registration. For the time-zone findings below, independent prefix data supports a table discrepancy. Actual delivery and current assignments require separate evidence.

## Newly confirmed findings

The linked assessments give the evidence, proposed correction and regression objective. This list includes test gaps and performance issues.

| Finding | Reviewed severity | Confirmed scope |
| --- | --- | --- |
| [L-1778](medium/L-1778.md) | medium | A previous request’s town can skip fresh ZIP capture |
| [L-2723](medium/L-2723.md) | medium | Retrying an older license list can undo restored choices |
| [L-0064](medium/L-0064.md) | medium | Health watcher can forget a second failed probe during a database outage |
| [L-1595](medium/L-1595.md) | medium | Explicit all-minor age ranges can miss age-stop handling |
| [L-2043](medium/L-2043.md) | medium | Area code 986 lacks Pacific time |
| [L-2049](medium/L-2049.md) | medium | Area code 418 lacks Atlantic time for documented prefixes |
| [L-1415](medium/L-1415.md) | medium | An older signup resume can overwrite a newer email-only wait |
| [L-2844](low/L-2844.md) | low | A nonmatching pest identity response can settle a pending account in the API |
| [L-0027](low/L-0027.md) | low | Retention sweep can delete the mailbox of a newly queued delayed notice |
| [L-2200](low/L-2200.md) | low | A held email producer can clear an active drain lease |
| [L-0441](low/L-0441.md) | low | Password computation runs synchronously in an async API |
| [L-0775](low/L-0775.md) | low | Scorecard repeats lifetime ranking across windows |
| [L-1423](low/L-1423.md) | low | Missing signup can return the wrong license lookup error |
| [L-1315](low/L-1315.md) | low | Upgrade can renumber a quote awaiting reconfirmation |
| [L-1560](low/L-1560.md) | low | Retirement command reports success on unknown versions |
| [L-1561](low/L-1561.md) | low | Out-of-range retirement input reported as database failure |
| [L-1650](low/L-1650.md) | low | Non-smoking signage can trigger a false emergency |
| [L-1655](low/L-1655.md) | low | Spanish photo wording can trigger an electrical emergency |
| [L-1747](low/L-1747.md) | low | Alarm panel can add an unrelated electrical upgrade |
| [L-2042](low/L-2042.md) | low | Area code 574 lacks Central time |
| [L-2048](low/L-2048.md) | low | Area codes 606 and 423 lack Central time |
| [L-2460](low/L-2460.md) | low | Random source failure reuses one chat form identifier |
| [L-0629](low/L-0629.md) | low | Payment replay can defer rollback until connection reuse |
| [L-1741](low/L-1741.md) | low | Uncertain commit can duplicate a limit alert |
| [L-1926](low/L-1926.md) | low | Text pick enumerates jobs before locking |
| [L-0281](low/L-0281.md) | low | Concurrent departures can lock jobs in opposite orders |
| [L-0306](low/L-0306.md) | low | Missing diagnostic on data-download provider failure |
| [L-0367](low/L-0367.md) | low | Missing diagnostic on sign-in provider failure |
| [L-2585](low/L-2585.md) | low | Literal business names can be read as wildcards |
| [L-1404](low/L-1404.md) | low | Signup scans already deduplicated categories repeatedly |
| [L-1606](low/L-1606.md) | low | School detection repeatedly normalizes overlapping suffixes |
| [L-1659](low/L-1659.md) | low | Street matching scans past the configured word limit |
| [L-1880](low/L-1880.md) | low | Filler trimming repeatedly shifts the remaining words |
| [L-0220](low/L-0220.md) | low | Billing test misses role-refusal ordering |
| [L-0255](low/L-0255.md) | low | Reply tests omit initially absent portal links |
| [L-0270](low/L-0270.md) | low | Download tests omit malformed input attempt accounting |
| [L-0371](low/L-0371.md) | low | Sign-in tests omit malformed input attempt accounting |
| [L-2473](low/L-2473.md) | low | Replay cap test skips malformed-line assertion |
| [L-1410](low/L-1410.md) | low | Incomplete phone records can produce unusable contact choices |
