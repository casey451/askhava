# `laftly-calls` file map

One line per source file: the first sentence of its header. If a file is missing here, `src/` is the truth.

- `src/api.rs`: The public face of `laftly-calls`: everything other crates may call.
- `src/call_back.rs`: Lets a homeowner call the business back on the masked number it called from.
- `src/close_tasks.rs`: Runs the queued closes of masked call lines.
- `src/contact_records.rs`: Says whether `calls` still holds a contact, asked before that contact is deleted.
- `src/count_purge.rs`: Deletes old counts of wrong PINs and refused LINK replies, once a day.
- `src/handlers.rs`: Builds the script that bridges a masked call, and logs the call when it ends.
- `src/lib.rs`: Masked numbers and masked calls (`laftly-calls`, layer 5).
- `src/lifecycle.rs`: Decides when a masked line closes and which staff phones may use it.
- `src/link_reply.rs`: Links a blocked staff phone, by a "LINK 1234" text or by the link in an email.
- `src/link_request.rs`: Remembers for 24 hours the unlinked phone that got through with a PIN.
- `src/models.rs`: The `calls` tables and the queries on them.
- `src/owner_calls.rs`: Calls the owner's own phone about a critical safety alert.
- `src/pick_line.rs`: Says whether one pick already has its own masked line.
- `src/pins.rs`: Gives each masked line a random PIN, and answers one turn of an incoming call.
- `src/routing.rs`: Decides who an incoming call to a masked number reaches.
- `src/rules.rs`: The rules that say what a logged call means, with no database.
- `src/safety_key_retry.rs`: Keeps the key pressed on a safety call when the database fails.
- `src/safety_switch.rs`: Stores the owner's switch for the safety voice call and the lawyer's approval behind it.
- `src/scorecard_inputs.rs`: Counts the masked calls that ended in a period, and those a person answered.
- `src/service.rs`: Gives a connected job its masked number, and checks the opt-out list before an automated call.
- `src/voice.rs`: Builds and places the safety call, and the owner's bridge to a homeowner.
- `src/voice/placement.rs`: Records that a safety call was dialed, and repairs a missing audit row without calling again.
- `src/whos_calling.rs`: Texts the homeowner which business will call, and from what number.
- `src/tests/`: unit tests (2 files).
- `src/voice/safety_calls.rs`: Places safety calls and records their outcomes.
