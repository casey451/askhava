# `laftly-jobs` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/api.rs`: The public face of `laftly-jobs`: everything other crates may call.
- `src/business_numbers.rs`: Counts how one business's connected jobs ended, for "Your numbers" in the portal.
- `src/emergency_mark.rs`: Marks an open job as an emergency when the homeowner chooses that later.
- `src/feedback_of_job.rs`: Gives a job's feedback for the homeowner's "Download my data" file.
- `src/feedback_purge.rs`: Blanks the words of a homeowner's feedback, after 3 years or on "Delete my data".
- `src/final_event.rs`: Tells `picks` when a job is over, so waiting picks end and the other quoters hear it once.
- `src/flag_inputs.rs`: Records check-in answers, and counts the unhappy ones for the owner's warning flags.
- `src/followups.rs`: Follows up a connected job: check-ins on day 3 and day 14, and one request for feedback.
- `src/handlers.rs`: The events `jobs` queues for other modules, such as "text the homeowner".
- `src/job_facts.rs`: Stores a job's trade and the job types it may be.
- `src/job_lookup.rs`: Finds a job by the number its texts carry.
- `src/lib.rs`: A job's life from request to finish (`laftly-jobs`, layer 4).
- `src/line_close.rs`: Asks for the masked phone line to be closed when a job ends early.
- `src/models.rs`: The `jobs` tables and the queries on them.
- `src/payment_wait.rs`: Hands the end of the payment wait to `picks`, which knows whether the pick is on hold.
- `src/purge_events.rs`: Starts the timed clean-up of a closed job's data.
- `src/quote_token.rs`: Issues, replaces, shuts off and looks up the link to a homeowner's quote page.
- `src/report_facts.rs`: Reads the trade and job types of many jobs at once, for the monthly accuracy report.
- `src/request_counts.rs`: Counts each trade's requests this month and reports them to `ops`, once an hour.
- `src/rules.rs`: The rules of a job's life with no database: which moves are allowed and when a wait ends.
- `src/scorecard_inputs.rs`: Counts requests for the owner's pilot scorecard. Read only; counts and IDs.
- `src/service.rs`: Creates a job, moves it along an arrow and runs its timers.
- `src/status.rs`: The twelve statuses of a job and the arrows between them.
- `src/timer_backstop.rs`: Checks once a day that every open job still has a working timer.
- `src/tests/`: unit tests (4 files).
