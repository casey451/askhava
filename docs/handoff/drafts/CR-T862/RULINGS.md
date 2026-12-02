# Fable's rulings on CR-T862 and B02 (Dec 1 2026, about 17:05Z)

1. **E02 policy: exactly one literal address.** The update-choice answer is kept only if, trimmed, it is one literal address with exactly one `@` and no `<`, `>` or whitespace; anything else returns false with no row and no audit; `  Zelda@Example.Invalid  ` is kept lowercased. D-5997's copied shape check stays, applied after the literal test.
2. **E02 placement: stage 5, no new task.** One goal/acceptance sentence on the unbuilt caller (T892's store, T878), which refuses before calling `keep_conversation_address`. The same check inside the privacy entry point goes with ruling 3.
3. **E01 + E03: one stage-6 task, Gate C blocker, grouped with CR-RETENTION R03** (lifecycle fence). Every per-contact vault write (conversation email, in-flight photo) takes the retention/homeowner lock in purge's order and rechecks the contact's deletion generation before writing; a write begun before a committed delete writes nothing; an identical address rechecked inside the lock writes no row and no audit. Two-connection barrier tests, no sleeps. T862 merges as is (fake data only before Gate C).
4. **E03 is not a residual** (D-5956 is an explicit contract; the fence fixes it).
5. **B02 numbers: reuse the portal caps**, 10 per IP per hour and 5 per number per Arizona day (PICK-055 precedent).
6. **B02 counters: separate.** A web-chat code send is admitted only under `web_chat.code_sends_per_ip` (10/hour) and `web_chat.code_sends_per_number` (5/Arizona day, keyed as intake's per-phone limit); a refusal shows the D-3744 "codes can't be sent right now" line with 200 and makes no Verify call. Accepted residual: up to 10 sends a day per number across portal and web chat.
7. **B02 placement: stage 6, Gate C blocker.**
