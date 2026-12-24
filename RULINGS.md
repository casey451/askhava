# Fable's rulings, Dec 23 2026 (second set). Spanish is draft for native review.
L-3452 ALONE, amends D-3723, D-3724. Blank ROC number in ROC category: refuse on form: "Enter your ROC license number." / "Escriba su número de licencia del ROC." (verify the blank case). No list imported: store posted number unbound with sign-up, bind on the cookie's next step once a list exists; 503 stays meanwhile. Add "ROC list imported" to resume and Gate C readiness checks.
L-3453 BATCH. 422 and "Nothing was saved. Your license does not cover some of these job types. Check the list and save again." / "No se guardó nada. Su licencia no cubre algunos de estos tipos de trabajo. Revise la lista y guarde de nuevo."
L-3032 BATCH, amends D-1190: "a new quote is any rise in the job's count of confirmed quotes, including ones later withdrawn." 3-hour gap unchanged.
L-2958 BATCH (with next two, one commit each), amends D-3316: run continues across a comma; a number word counts as one digit. Add only comma to -./#.
L-2963 amends D-1025: "1 or more letters or digits, a dot, 2 or more letters."
L-2985 amends D-3021: fixed list gains edu gov xyz dev io ai tv cc ly gg mx ca uk; never everyday words (me es app shop store site page link pro online email).
L-3379 ALONE, amends D-7583: after verbless a/para, llevar, traer, buscar count like recoger, dejar; errand must still end in the person; no clitic forms.
L-3380 no change, by decision D-7583.
L-3301 ALONE migration: 7 days then daily purge (as L-1177, L-1259).
L-3406 log only, amends D-1953(b): "a per-IP limit, like the per-phone one, alerts Normal; one source over its limit is not a burst." If no shared web-chat limit alerts High, drop .quiet() instead.
L-3237 BATCH strings only: missing Spanish for button, unmatched lines, code-field hint, headings; no layout change.
L-3314 BATCH: change words, don't attach: "Save the contact card linked at the end of this email, ..." keep BIZ-046 sentences; update pin in business_consent.rs, log under rule 6.
L-3143 BATCH in picks (D-7636): carry the open row's tries into the new row in both senders. "SEC-055's no-reset rule holds for pick codes too; D-2348 left picks their own rows, not their own reset."
Auto-confirm L-3098 L-3099 L-3255 L-3256 L-3257 L-0681 L-0680: don't fix now; plan change adds the IDs to the task that wires auto-confirm, close on #2213 as "unreachable today, owned by T###"; if no queued task, top of for-casey-review.md and tell Fable.
## Conditions checked (main 91bc816aee)
Auto-confirm: T689 (QUEUED) wires it, so the seven IDs go into T689.
L-3406: app/intake/src/limits.rs has no shared web-chat limit (only WEB_CHATS_PER_IP), so the ruling's fallback applies: drop .quiet() there. BATCH, intake.
## Process rulings (Fable, Dec 23, 1:40 pm)
One squash may bring in a green stack: <=5 branches or 1,500 lines, each Opus-approved, body lists L-ID, cause, reviewed commit; a reviewer confirms the tip holds exactly the reviewed commits; at most one plan change per squash (so a group shares ONE decision number); excluded: migrations, vault key/seal, who may be texted, money, high, runner/, .github/.
Ally may skip when HEAD^{tree} == HEAD^1^{tree}, two parents, HEAD^2 on main's first-parent line, Ally green in every attempt of a push run on HEAD^1; never under workflow_call; doubt = run. Goes alone. Do it because more than ten merges remain.
## Emergency hold (Fable, Dec 23, 3:15 pm), L-3431, D-7635, amends D-128, D-7406
A. Fail closed. D-7406's negation and question tests first; a new hazard word is a new hazard. SAFE only when the reply has a safe phrase and every other word is harmless. Harmless, kept short: I, we, we're, I'm, everyone, all; family words joined to the safe phrase ("my kids and I are safe"); out, outside, now, here, afuera, ya, aquí; yes, ok, sí; thanks, thank you, for your help, gracias; "nobody is hurt", "no one is hurt". NOT "shut off the gas" or other action stories. One-word SAFE, SEGURO, SEGURA still end the hold.
C. Safe phrases added, only with A: "we're all fine", "everyone is ok", "all good", "estamos bien", "todos bien", "ya salimos", "estamos a salvo", "a salvo". "No one is hurt" alone is not one.
B. Re-ask: on the first reply in a hold that is neither SAFE nor a new hazard, once per hold, at any hour (QH-004: a direct reply within 15 minutes of her text; later it waits for the window).
 EN: "Laftly: We can't send help. If anyone is in danger, call 911. Your request waits until you reply SAFE."
 ES draft: "Laftly: No podemos enviar ayuda. Si alguien está en peligro, llame al 911. Su solicitud espera hasta que responda SEGURO."
 Reminder line while a hold waits: "Your request is waiting. Reply SAFE when everyone is safe." / "Su solicitud está en espera. Responda SEGURO cuando todos estén a salvo."
 Brand token as in the other templates. No cause, symptom or shutoff advice.
Spec: INT-025 gains the phrases, the harmless-word rule and the re-ask; INT-004's "no other safety text exists" gains "except the INT-025 re-ask". Both templates marked for the safety desk check. Item at the TOP of docs/for-casey-review.md. New test-design row; the reviewer's replies as a table test with an expected result each. One PR, alone: reader in one commit, re-ask and reminder in a second. Opus reviews by re-running the table.
### Emergency hold, seven answers (Fable, 3:22 pm)
1. "yes" and "ok" stay safe; so do "yes thanks", "ok thank you", "si gracias", "yes we are"; are, am, is are harmless.
2. Fixed phrases are removed FIRST, then D-7406's negation test runs on the rest: "nobody is hurt", "no one is hurt", "no hay nadie herido", "don't worry", "no se preocupe", "no se preocupen". Any other negation holds. ("we're safe, don't worry" stays safe; no test change.)
3. "gracias por su ayuda" harmless.
4. Safe phrases too: "we're out", "we're outside", "everyone is out", "I'm out".
5. Harmless too: everybody, "we're good", too, yep, thx, "we r", "me and my kids" as a joined subject.
6. "here" directly after everyone, everybody or all keeps the hold; "we're safe here" is safe.
7. The safe phrase needs a subject that includes her (I, we, everyone, everybody) or none (a bare "safe"). "My kids are safe" holds.
close_by_text.rs "I am safe. The plumber had to cancel" becomes a hold with the re-ask: change that assertion, named in D-7635 as a spec-backed test change under rule 6 (INT-025).
### Emergency hold, final (Fable, 3:27 pm; overrules answer 1, widens answer 6)
- Bare "ok" and "yes" KEEP the hold and get the re-ask: "ok", "ok thanks", "ok thank you", "ok gracias", "está bien", "yes", "yes thanks", "sí", "si gracias". Still safe: "we're ok", "I'm ok", "yes we are", "yes we're safe" (a subject that includes her).
- If she answers the re-ask itself with a bare "ok" or "yes", the re-ask may go a second time, in that one case, same text. Cap: two re-asks per hold; then the reminder naming SAFE.
- INT-025 loses "and so does a plain OK or Yes". D-7635 amends D-128 and D-419's reading, and names each changed test on main as spec-backed under rule 6. for-casey-review.md top item says it reverses wording he approved in D-128 ("Fix it all").
- "here" or "aquí" anywhere in the same clause as everyone, everybody, all, todos keeps the hold; "we're safe here" counts.
- L-0702 (Fable, Dec 23 7:45 pm): name the link on exhausted refusals too, with a reason ("wrong code" / "tries used up"); D-1777's 5-try cap counts only "wrong code"; `td_sec_38_twenty_checks_with_one_try_left_reach_verify_once` counts by that reason (spec-backed test change, SEC-004, D-1777). In a portals audit batch.
- Spanish address (Fable, same): "Spanish addresses the reader as usted in every text, email and page." Goes into docs/voice.md; pick_code.html's "tú" lines change with D-7646, words only, drafts for native review.
- Decision numbers: D-7656 money, D-7657 texted-phone link (L-2868), D-7658 retention.
Numbers: D-7660 portals 2 (reads), D-7661 portals 3 (tests, Alert, hour edge), D-7652 site; server 2 needs one.
## Rule changes, Fable, Dec 23, 10:40 am (copied from his record)
- L-1932 ALONE migration: a contact created by a typed number is deleted 48 hours after creation if it has no verified code, request, job, consent record, opt-out event or stated name. New PRIV line with that wording.
- L-2862: commit a pending-send marker, call Verify with no connection held, then record the step; a retry reuses the same Verify key. Find the decision that asks for "one transaction" (D-5218 may not be it) and amend that.
- L-2868 (D-7657): send the email now without digits; do not store them (PRIV-002). Amends D-5174. Draft, English with a Spanish twin: "{member} linked a new phone to {business} on Laftly. It works only after you approve it: {link}".
- L-1289 ALONE migration: CON-022 gains: "For a number with no message, the 5 years run from its newest consent or opt-out event."
- Retention, D-7658, migration: L-1177, L-1259, L-3301: 7 days, then deleted daily. L-1241: code challenges 30 days from creation, also after "Delete my data". L-1282: web chat sessions 7 days after they start; if another row references a session, clear the digest instead of deleting.
- All periods go into docs/for-casey-review.md for a legal read before Gate C.
## Migration numbers handed out Dec 24 (merge in this order)
0259 is the other session (#2412). Ours: 0260 indexes, 0261 retention (D-7658), 0262 L-0620, 0263 L-1289, 0264 L-1932, 0265 L-2117, 0266 L-1948 if it needs one.
## Later rulings (Fable, Dec 24)
- City license number: its own screen (LIC-011, BIZ-022): letters, digits, spaces, - / . #, 64 at most, no @ or domain, refused only when its digits read as a US phone number. In D-7653.
- Quote note gate: count Spanish teens and tens as digits; 7 or more in one run bounces; a run ends at "o", "a", "entre", a "y" between two tens, or a price or unit word (amends D-7641). In D-7653.
- Real email from the test site: D-7668, only to listed addresses, after T1030.
- The migration numbers above are out of date: 0259 and 0260 are taken; use the next free one.
