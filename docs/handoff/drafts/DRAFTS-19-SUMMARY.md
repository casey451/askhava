# DRAFTS-19 summary

Static implementation drafts for eight tasks; no code, compile, PostgreSQL, CI or E2E execution. Dependency state not independently verified. Estimates are rough implementation diff ranges; copied draft exemption only where ruled.

| Task | Status | PLAN GAPs found | Est. changed lines | Biggest risk |
|---|---|---:|---|---|
| T930 | READY conditional | 0 | 120–250 | Role map must match actual producers; unmapped fallback and old-address exception must survive. |
| T931 | READY conditional | 0 | 160–300 | Leave races with link consumption; avoid business-row/login-link lock inversion. |
| T932 | READY conditional | 0 | 180–330 | PIN turn 1 and first turn both have tries_call=0; preserve public CallTurn and binding before contact reads. |
| T933 | READY conditional | 0 | 90–180 | Legacy absence vs malformed present timestamp and inclusive 5-second bound. |
| T801 | READY conditional | 0 | 450–700+ | Consent/dispatch handoff must be atomic across session retries and inbound SMS; avoid unowned contract changes. |
| T860 | READY conditional | 0 | 320–500 | Page timer must start only on authorized render; durable notice atomically stored before worker commit. |
| T863 | HOLD | 2 | 220–500 + scope expansion | Confirmed missing schema/destination binding; original address cannot be reconstructed after replacement. |
| T876 | READY conditional | 0 | 90–190 | Queue exactly once inside cards-out tx, using update address not pick-shared email. |

T863 requires explicit scope/ruling before claim: email attempt channel and immutable original destination binding. The gap count refers to two related gap categories, not the number of files. Other drafts have conditional tripwires, not verified clean builds. T801 line budget is especially tight; do not assume copied-line exemptions.

All drafts use only supplied package. Existing test draft results are referenced, not reproduced as new runs.
