# `laftly-calls` file map

Generated on 2026-12-15 from each file's first `//!` sentence at `main` 77b0d43. Files added since may be missing: `ls src/` is the truth.

- `src/api.rs`: The public face of `laftly-calls`: everything other crates may call.
- `src/call_back.rs`: A homeowner's call back over her masked line.
- `src/close_tasks.rs`: The queued closes of masked call lines.
- `src/count_purge.rs`: The daily delete of old PIN-try and refused-LINK counts.
- `src/handlers.rs`: The masked call's TwiML and its finished-call log.
- `src/lib.rs`: Calls (`laftly-calls`, layer 5): masked numbers and masked calls (docs/architecture.md section 3).
- `src/lifecycle.rs`: When a masked line closes, who may use a staff phone on it, the LINK request after a blocked call and the service number's greeting.
- `src/link_reply.rs`: The business's "LINK <PIN>" reply that links a blocked phone.
- `src/link_request.rs`: The pending link a blocked call leaves once it connected a line.
- `src/models.rs`: The `calls` rows and their queries, all in the `calls` schema.
- `src/owner_calls.rs`: Calls to Casey's own phone about a critical safety alert.
- `src/pick_line.rs`: The read of one pick's own masked line.
- `src/pins.rs`: A random stored PIN per line and the stored PIN-try counts behind the inbound voice webhook.
- `src/routing.rs`: PIN routing on a masked line and the paid-business read-back.
- `src/rules.rs`: The pure call-log rules: who called, who answered, whether that is talking and whether it is a business call attempt.
- `src/safety_key_retry.rs`: The safety call's key press, kept when the database fails.
- `src/safety_switch.rs`: The stored owner-portal "safety voice call" switch and Casey's recorded TCPA attorney approval.
- `src/scorecard_inputs.rs`: The pilot scorecard's masked-call input.
- `src/service.rs`: Giving a connected job its masked number, and the list check before an automated call.
- `src/voice.rs`: The homeowner's voice code call, the safety voice call and Casey's bridge to a homeowner.
- `src/voice/placement.rs`: Safety dial evidence and audit recovery without another call.
- `src/whos_calling.rs`: The who's-calling text.
- `src/tests/`: in-crate tests (3 files).
