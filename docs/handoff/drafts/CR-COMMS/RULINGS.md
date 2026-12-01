# Fable's rulings on CR-MONEY and CR-COMMS (Dec 1, 2026, ~02:25Z; under Casey's "Have fable make any decisions")

Opus verified every finding against main 082329c6 first: M01 CONFIRMED, M02 CONFIRMED, M03 CONFIRMED (already owned by T797), C01 NOT A DEFECT, C02 PARTLY, C03 PARTLY, C04 PARTLY, C05 CONFIRMED, C06 CONFIRMED, C07 CONFIRMED, C08 PARTLY.

1. Five new stage-5 tasks: M02 (quote-edit lock order, app/quotes/src/intake.rs only); M01 (card-fingerprint producer and free-win gate); B = C05+C06+C07 (left-business and role gates); A = C02+C03 with a C04 pin test; C = C08 (line close by line id).
2. Accepted residuals: C01 (spoofed caller ID on a linked phone; CALL-002/003 intended) and C04 (close-vs-call race equals a call a few ms earlier), each with a decisions.md entry and a for-casey-review.md line. M03: no new task; T797's goal (8) already covers it, add a note citing CR-MONEY M03.
3. M01: a free first win requires a saved card whose fingerprint is recorded and has passed the FEE-011 shared-entity check first. With no card on file, Confirm asks for a card save (no charge) before granting the free win. If the changes file explicitly says a free first win needs no card, log the conflict per BUILD_BRIEF.md:539 and keep the card-first rule. Log the added business step in decisions.md and for-casey-review.md. If the Stripe stand-in must return a fingerprint, that is a protected-path (stand_ins/) harness sub-task with Opus review, landed before the app task.
4. All five in stage 5. Only A and C may move to a Gate C blocker list if Thursday is at risk (with a decision); M01, M02, B never move.
5. Order: M02 first (front of claim_first); M01 next (harness part first if needed); B once T382, T734, T793 have merged (if one is far back, split C06 into its own task behind only its real dependency); A then C after T925, never in parallel (same calls code).
6. Tests-first drafts from ChatGPT for M02, M01 and B. A's C02 test uses a stand-in signed fixture (fake data), said so in its prompt.
7. Each task updates docs/decisions.md; B's entry closes known gaps D-3045(3) and D-3045(4).
