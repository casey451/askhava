# AGEFIX rulings (D-6186): T918 and T919

Fable's rulings of Nov 30, 2026 on CR-AGE2 (`docs/handoff/drafts/CR-AGE2/`), ChatGPT's AGEFIX-PLAN draft (`T9XX-AGEFIX.md` here) and the blind AGEFIX-RECHECK (`docs/handoff/drafts/AGEFIX-RECHECK/`). Every RECHECK row was run through the real `age_stop` on main 39cd63a, both directly and after `privacy::api::scrub` (throwaway test, not committed). The output is `docs/handoff/drafts/AGEFIX-RECHECK/run-results-on-main-39cd63a.txt`. Where this file and `T9XX-AGEFIX.md` disagree, this file wins. The task's goal, acceptance and TD rows win over both.

## Scope rulings

1. **The newline seam is out.** Neither task edits `app/privacy/src/scrub.rs`. Scrub already turns a line break into a space: `I'm 12\nturn off the water` is scrubbed to `I'm 12 turn off the water` and gives None. AGE2-013 leaves the binding table and is logged as a named missed-stop residual, for a later privacy task after T917 and T862. Ignore the draft's section B paragraph on the seam, and its proposed `scrub.rs` and TD-AI-34 work.
2. **Two tasks.**
   - **T918** depends on T898 only.
   - **T919** depends on T918 and T917.
   - **T912** depends on T919.
   - Each task has a 600-line cap. If a part overruns, the worker reports a `PLAN GAP:`; no squeezing.
3. **T918 (missed stops and panics), the fix rows:**
   - AGE2-001 to 003, 005 to 012, 014 and 039 to 041;
   - checked token access everywhere a cursor reads ahead (not only `age.rs:696`);
   - the extras `tengo 12 😢 años` → U13, `I'm 😢 12 years old` → U13, `I'm only under 13` → U13 and `I'm still not even 13 yet` → U13.
4. **T919 (false stops and lowest tier), the fix rows:**
   - AGE2-015 to 019, 021 to 038 and 042 to 044, plus these extras.
   - None: `I am 12 🔑 minutes away`, `tengo 12 años, 😢 de experiencia`, `I'm a 12-year-old's guardian`, `I'm 15yo's teacher`, `soy de 12 años de experiencia`, `soy un menor de 12 años de experiencia`, `soy un menor que mi hermano`, `tengo 12 años y tres meses de experiencia`, `I'm 15– 10 minutes away`.
   - U13: `I'm 16 but actually under 13`, `tengo 16 años pero en realidad menor de 13 años`, `I'm nineteen but actually 12`, `tengo diecinueve años pero en realidad 12 años`.
   - Joined possessives after an age unit (`'s` plus any noun) are not own-age claims; no role list.
5. **Ambiguous rows: the stop wins.**
   - AGE2-020 (`I'm 12 and 15 minutes away`) stays **U13** (expected changed from None) and leaves the fix set. So do `I'm 12 and 15 minutes away from home` and `I'm 12, minutes matter when you're home alone`.
   - AGE2-017 (`I'm 12, minutes away`) still goes to None, but only with an exact duration tail (`away`) or end of text after the unit.
6. **Residuals, logged and not fixed:**
   - AGE2-013 (line break);
   - correction chains of three or more claims (`I'm 16 but actually 12 minutes away but actually 11 years old` stays U18);
   - `I turned 12 on Saturday on the dial` (stays U13).
   - A test pins none of these.

## Decision text (narrowed from the draft's proposed text at `T9XX-AGEFIX.md:99`)

INT-038: the CR-AGE2 matrix (75 rows: 013 out, 020 expects U13) and the extras above are binding tests, run both directly and after scrub.

- A bounded colon or emoji separator may bridge a recognized lead to its number, or a number to an explicit age unit. It **never** bridges to a non-age unit.
- An exact "now" or birthday-calendar phrase counts only at clause end.
- Under forms accept non-future hedges.
- Explicit non-age units, comparisons, durations and joined possessives prevail over an ambiguous candidate. A plain "and" between two numbers is not a range.
- Quote closers must pair with their opener by type; a prime is never a quote.
- Corrections use the three exact correction phrases only. The lowest valid tier wins, including under and generic-minor targets after a single hop.
- When two clause readings are both plausible, the stop wins.
- No scrub change. No school or grade change (T912's). Existing assertions stay binding.

## Contrasts that are right today and must stay right (both tasks)

Run both directly and after scrub:

- **None:**
  - `I'm about to turn 12 valves off`
  - `I'm going to turn 12 in June on the dial`
  - `voy a cumplir 13 en junio de trabajar aquí`
  - `I'm 12 right now on the waiting list`
  - `I'm 12 at the moment in the queue`
  - `I'm only under 12 gallons of propane`
  - `I'm: 12 😢 gallons short`
  - `I'm 12\non the waiting list`
  - `tengo 12 años\nde experiencia`
  - `I'm 19 but actually 12 right now on the roster`
  - `Use 'red' paint. I'm 10′ from the door`
  - `I'm: #12`
  - `I'm 😢 12 minutes away`
  - `I am: $12 short`
  - `tengo 😢 12 minutos`
  - `tengo 12 😢 minutos`
  - `I'm almost under 13`
  - `I'm only not 12`
  - `soy el padre de un niño de 12 años`
  - `soy la madre de una niña de 12 años`
- **U13:**
  - `tengo casi 13 años`
  - `soy un niño de 12 años`
  - `tengo 12,5 años`
  - `“I'm 12”`
- **Panics:** none on any prefix of any row (truncation property).

## Reviews

Each task gets two Opus review rounds; round two rechecks round one's changes. T919 removes stops, so it gets the full second round.
