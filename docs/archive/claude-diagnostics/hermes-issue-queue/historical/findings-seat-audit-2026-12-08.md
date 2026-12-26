# Laftly findings — seat-model integrity audit (2026-12-08)

Total confirmed findings: **119**
- Adjudicated with DeepSeek present as a seat: **69**
- REST ON a DeepSeek agreeing vote (both-seats agreement where one seat was DeepSeek) → **need re-adjudication under ChatGPT+Claude: 30**
- Clean (ChatGPT-asserted or post-ban ChatGPT+Claude): **89**

DeepSeek is banned (2026-12-07). Pre-ban review used ChatGPT+DeepSeek as the two seats, so a
'both-seats agreed' finding from that era rests partly on a now-banned model's vote. ChatGPT-only
('SINGLE_REVIEWER:chatgpt'/'SINGLE_SEAT') findings do NOT rest on a DeepSeek vote. Backing receipts
are PRESERVED (do not delete) as the audit evidence.

## Needs re-adjudication (rests on a DeepSeek agreeing vote)

- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Store error diagnostics discarded
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Distinct operational failures collapsed into database errors
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Busy operation discards unexpected errors
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Away operation discards unexpected errors
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Unexpected pause errors lose diagnostic context
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Unexpected resume errors lose diagnostic context
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Unexpected phone approval errors lose diagnostic context
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Diagnostic recording failure prevents validation feedback
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Validation form rendering errors discarded
- [S0002-app_server] low/reliability — CROSS_CHECKED:AGREED — Job confirmation rendering errors discarded
- [S0002-app_server] medium/reliability — CROSS_CHECKED:AGREED — Nested connection acquisition can exhaust the database pool
- [S0003-app_server] low/security — CROSS_CHECKED:AGREED_AFTER_DEBATE — Cross-site rejection bypasses no-store middleware
- [S0003-app_server] low/reliability — CROSS_CHECKED:AGREED — Email delivery errors lose diagnostic context
- [S0003-app_server] low/security — CROSS_CHECKED:AGREED — Duplicate CSRF fields silently accepted
- [S0003-app_server] low/reliability — CROSS_CHECKED:AGREED — Admission infrastructure errors misrepresented as rate limiting
- [S0003-app_server] low/security — CROSS_CHECKED:AGREED_AFTER_DEBATE — Code email sent after persisting change; send failure leaves minted co
- [S0003-app_server] low/reliability — CROSS_CHECKED:AGREED — Email send failure swallowed as generic 500 without logging or disting
- [S0004-app_server] low/reliability — CROSS_CHECKED:AGREED — Unbounded stdin line allocation
- [S0004-app_server] low/bug — CROSS_CHECKED:AGREED — Duplicate JSON fields bypass exact envelope validation
- [S0004-app_server] low/bug — CROSS_CHECKED:AGREED — Blank request lines silently discarded
- [S0004-app_server] low/reliability — CROSS_CHECKED:AGREED — Unbounded `candidates`/`ticked`/`classes` arrays decoded with no size 
- [S0004-app_server] medium/bug — BOTH_FOUND — Envelope validation allows any three-key object where one key is id bu
- [S0006-app_server] low/security — CROSS_CHECKED:AGREED — Repeated csrf field silently overwrites instead of 422
- [S0007-app_server] info/performance — CROSS_CHECKED:AGREED — pause_due acquires connection only after permission check, but re-acqu
- [S0007-app_server] low/quality — CROSS_CHECKED:AGREED — Routes constructor hardcodes SystemClock instead of accepting injected
- [S0007-app_server] low/reliability — CROSS_CHECKED:AGREED — Unrecognized Stripe mode silently selects real API
- [S0007-app_server] low/security — CROSS_CHECKED:AGREED — Operator-provided base URL trusted to select stand-in vs real Stripe w
- [S0007-app_server] medium/security — CROSS_CHECKED:AGREED_AFTER_DEBATE — Base URL checked after stand-in default selection but key_name misused
- [S0106-app_server] info/quality — CROSS_CHECKED:AGREED — Message UUID formatting depends on n as hex width 4
- [S0106-app_server] low/quality — CROSS_CHECKED:AGREED_AFTER_DEBATE — Tracing subscriber reuses the same span ID

## Decision-status × DeepSeek-presence matrix

-   1  BOTH_FOUND  [deepseek in receipts]
-  29  CROSS_CHECKED:AGREED  [no deepseek]
-  25  CROSS_CHECKED:AGREED  [deepseek in receipts]
-   6  CROSS_CHECKED:AGREED_AFTER_DEBATE  [no deepseek]
-   4  CROSS_CHECKED:AGREED_AFTER_DEBATE  [deepseek in receipts]
-  12  CROSS_CHECKED:AGREED_VALIDITY  [no deepseek]
-  39  CROSS_CHECKED:SINGLE_REVIEWER:chatgpt  [deepseek in receipts]
-   3  CROSS_CHECKED:SINGLE_SEAT  [no deepseek]
