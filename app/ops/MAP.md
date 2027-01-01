# `laftly-ops` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/alerts.rs`: Raises, pushes and clears the owner's alerts.
- `src/api.rs`: The public face of `laftly-ops`: everything other crates may call.
- `src/audit_attempts.rs`: Counts tries at an outside effect in the audit log, so a retried task stops at a limit.
- `src/audit_subjects.rs`: Lists the records one kind of audit row is about, over a period.
- `src/contact_records.rs`: Says whether `ops` still holds a contact, asked before that contact is deleted.
- `src/delete_alert.rs`: Records failed deletion alerts once, including recovery after a failed alert write.
- `src/digest_rows.rs`: Reads and writes what the owner's weekly digest needs from `ops`.
- `src/help_keyword_of.rs`: Reads when a homeowner last sent HELP and when their contact was made, for their data file.
- `src/help_request_keys.rs`: Lists the help requests one homeowner asked, for "Delete my data".
- `src/help_requests.rs`: Stores help requests, their messages and the times someone sent HELP.
- `src/latest_audit.rs`: Reads the newest audit row of one kind.
- `src/lib.rs`: The audit log, the owner's alerts and the pause switches (`laftly-ops`, layer 1).
- `src/models.rs`: The records `ops` keeps: audit entries, alerts and pause switches.
- `src/owner_alerts.rs`: Lists the alerts that went to the owner's phone, and records "I've seen it".
- `src/safe_mode.rs`: Safe mode: pauses charges and releases while an urgent alert waits too long for the owner.
- `src/scorecard_inputs.rs`: Stores two scorecard inputs: "Not a fit for us" answers and the owner's weekly minutes.
- `src/service.rs`: Writes and reads the audit log, alerts and pause switches.
- `src/status_banner.rs`: The site's status banner: hidden by default, and cleared only by the owner.
- `src/volume_check.rs`: Checks once a day how full the database disk is.
