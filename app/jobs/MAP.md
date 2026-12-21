# `askhava-jobs` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/api.rs`: The public face of `askhava-jobs`: everything other crates may call.
- `src/business_numbers.rs`: One business's picked-to-finished counts for the portal's "Your numbers" panel.
- `src/emergency_mark.rs`: INT-029's emergency choice on a job already open.
- `src/feedback_of_job.rs`: A job's own feedback for the homeowner's "Download my data" file.
- `src/feedback_purge.rs`: Blanking the homeowner's feedback words.
- `src/final_event.rs`: The final-status event.
- `src/flag_inputs.rs`: The owner flag inputs from `jobs`.
- `src/followups.rs`: A Connected job's follow-ups.
- `src/handlers.rs`: The job events other modules act on: the homeowner-text event, the every-window-ended entry point `quotes` calls, and a Connected job's check-in reply.
- `src/job_facts.rs`: A job's catalog category code and remaining candidate job type codes, as append-only narrowing rows in `jobs.job_facts`.
- `src/job_lookup.rs`: A job by the number its texts carry.
- `src/lib.rs`: Jobs (`askhava-jobs`, layer 4): the job lifecycle state machine.
- `src/line_close.rs`: The masked call line's close after a job ends early: one queued task per move.
- `src/models.rs`: The `jobs` rows and their queries, all in the `jobs` schema.
- `src/payment_wait.rs`: Hands the versioned Payment pending timeout to `picks` and checks the current wait under lock.
- `src/purge_events.rs`: The retention purge's start: each closed job's close date handed to `privacy` as `core.task` events.
- `src/quote_token.rs`: Quote-page link tokens: issue, re-issue, revoke and resolve.
- `src/report_facts.rs`: Each listed job's category, job types and recorded question set version for the monthly intake accuracy report.
- `src/request_counts.rs`: Each trade's requests this calendar month, reported to `ops` for the coverage alert.
- `src/rules.rs`: Pure job-lifecycle rules: which moves are allowed and when each waiting status times out.
- `src/scorecard_inputs.rs`: The pilot scorecard's request inputs from `jobs`.
- `src/service.rs`: Job lifecycle orchestration: create a job, move it along an arrow, and run its timers.
- `src/status.rs`: The twelve job statuses and the arrows between them.
- `src/timer_backstop.rs`: Revives dead job timers and Payment pending handoffs using the original queue keys.
- `src/tests/`: in-crate tests (4 files).
