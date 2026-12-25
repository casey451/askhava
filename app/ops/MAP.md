# `laftly-ops` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/alerts.rs`: The delivery-rate and coverage alerts and the delivery alert's automatic acknowledgement.
- `src/api.rs`: The public face of `laftly-ops`: everything other crates may call.
- `src/audit_attempts.rs`: Audit rows that count attempts at an outside effect, so a retried task stops at a limit.
- `src/audit_subjects.rs`: The subjects of one audit action's rows in a window: a read-only reader for modules that may not query `ops.audit_log` themselves.
- `src/digest_rows.rs`: The weekly digest's `ops` readers and writers.
- `src/help_keyword_of.rs`: A homeowner's HELP record and her vault contact's creation time, for her "Download my data" file.
- `src/help_request_keys.rs`: The help requests one homeowner asked, by ID, for "Delete my data".
- `src/help_requests.rs`: Help requests: one row per request, its message references and the HELP keyword times.
- `src/latest_audit.rs`: The newest audit row of one action.
- `src/lib.rs`: Ops (`laftly-ops`, layer 1): the audit log, alerts and pause switches.
- `src/models.rs`: The records `ops` keeps: audit entries, alerts and pause switches.
- `src/owner_alerts.rs`: The owner portal's pushed-alert list and Casey's acknowledgement.
- `src/safe_mode.rs`: Safe mode: pauses charges and releases, and nothing else, while a pushed High alert stays unacknowledged.
- `src/scorecard_inputs.rs`: Two pilot scorecard inputs `ops` keeps for T158's page: the businesses' "Not a fit for us" answers and Casey's weekly minutes entry.
- `src/service.rs`: Writing and reading the audit log, alerts and pause switches.
- `src/status_banner.rs`: The WEB-007 site status banner.
- `src/volume_check.rs`: The daily database-volume check.
