# CR-AGE2 — T898 own-age detector: three-pass review

## 1. Verdict (3 lines)

**REVIEW-VERDICT: FINDINGS — do not approve T898 for child-safety release until the reproducible-by-trace defects are fixed and verified.**  
**Highest priority:** unchecked indexing can panic on incomplete age-unit clauses; explicit durations and possessive third-party ages can cause false purges; correction handling can lose the lower age.  
**Verification:** static source trace only, three focused passes, 76 exact vectors (43 finding/candidate vectors and 33 controls); no Rust execution or live deployment verification.

## 2. Findings table

Scope: `README_REVIEW_BRIEF.md`, `diffs/T898.diff`, applied `repo/app/intake/src/age.rs`, T898/T912 prompts, both earlier attempt-1 review files, TD-INT-61/TD-INT-20 tests, D-6147–D-6150, and detector-dependent scrub/caller seams. School and grade changes assigned to T912 are excluded. The zip passed `unzip -t`. This is a scoped review, not a full-tree audit.

**How to read:** `Under13` and `Under18` mean `Some(AgeStop::Under13)` and `Some(AgeStop::Under18)`. Each input is an exact JSON string (decode `\n` to a newline). Predictions are for direct `age_stop(input)`; separately run the raw input through `privacy::api::scrub` and record its exact output and result. The source consumes scrubbed text in production. A changed raw input may not reproduce the same direct result. No row is represented as a Rust test result. `extension` = outside or conflicting with a narrow enumerated rule; `semantic` = requires ambiguity/policy review; `seam` = depends on scrubber/detector contract. Other rows are defects or new coverage candidates against INT-038's own-age, duration, and lowest-age intent, not all are previously enumerated acceptance cases.

All unqualified evidence paths below refer to `repo/app/intake/src/age.rs`; `scrub.rs` refers to `repo/app/privacy/src/scrub.rs`. Lines are in the supplied applied tree. For the controls, the correct result is the current recorded requirement, including explicitly accepted residuals, not an endorsement of those residuals as ideal safety behavior.

| ID | Severity | Input (exact JSON string) | Predicted age_stop result | Correct result | Evidence path:line (age.rs unless noted) | Smallest fix |
|---|---|---|---|---|---|---|
| AGE2-001 | missed-stop | `"I'm: 12"` | None | Under13 | i_leads:379–394 → after_im:431–466 → number:675–687 (colon) | Accept bounded lead-to-number separator when the ensuing claim is otherwise valid. |
| AGE2-002 | missed-stop | `"I am 😢 12 years old"` | None | Under13 | after_im:431–466 → claim:638–640 → number:686 (Mark) | Allow bounded emoji separator, not a currency or address marker. |
| AGE2-003 | missed-stop | `"tengo 12 😢 años"` | None | Under13 | spanish_leads:504–517 → read_unit:786–795 → claim:650–657 (Spanish unit required) | Permit bounded harmless symbol between number and explicit age unit. |
| AGE2-004 | control | `"mi edad es: doce"` | Under13 | Under13 | my_age:539–554 skips marks → number:677–683 → tier:235–240 | Keep as control. |
| AGE2-005 | missed-stop (extension) | `"I'm about to turn 13"` | None | Under13 | HEDGES:25–31 lacks about to turn → after_im:434,466 → number:677–683 | Add explicit future-birthday hedge; N−1. |
| AGE2-006 | missed-stop | `"I'm turning 13 in June"` | None | Under13 | HEDGES:28 → claim:665–670 → strict:821–826 rejects in | Allow bounded calendar phrase after future-birthday lead, not distance/duration. |
| AGE2-007 | missed-stop | `"I'll be 18 in June"` | None | Under18 | i_leads:395–401 → claim:665–670 → strict:821–826 rejects in | Same calendar-boundary rule; test adult future age too. |
| AGE2-008 | missed-stop | `"voy a cumplir 13 en junio"` | None | Under13 | CUMPLIR:40–43 → spanish_leads:519–528 weak future lead → strict:821–826 rejects en | Add Spanish calendar boundary after explicit birthday lead. |
| AGE2-009 | missed-stop | `"I'm 12 right now"` | None | Under13 | claim:665–670 → strict:821–826; AFTER_AGE:46–52 lacks right | Accept right now as a phrase, not arbitrary right. |
| AGE2-010 | missed-stop | `"I'm 12 at the moment"` | None | Under13 | strict:821–826 permits at home only | Add exact at the moment boundary. |
| AGE2-011 | missed-stop | `"I'm only under 13"` | None | Under13 | after_im:432–434 invokes under_forms before hedges; claim:466 sees under → number:677–683 fails | Run under_forms on hedged position with appropriate semantics. |
| AGE2-012 | missed-stop | `"I'm still not even 13 yet"` | None | Under13 | after_im:433–434 → under_forms:470–480 misses still; claim:466 sees not | Apply under/not forms after non-future hedges. |
| AGE2-013 | missed-stop (seam) | `"I'm 12\nturn off the water"` | None | Under13 | Text::new:253–265 erases newline → strict:821–826 rejects turn; scrub.rs:755–765 also flattens newline | Preserve safe clause boundary from scrubber to detector; test same-line duration contrast. |
| AGE2-014 | code | `"I'm 12 years of age and"` | panic | Under13 | read_unit:797–802 → digits:696 indexes past end | Use checked token access, as for other truncated-unit panic vectors. |
| AGE2-015 | false-stop | `"I'm a 12-year-old's parent"` | Under13 | None | after_im:452–464 → read_unit:794–803 matches year old → claim:660–667 full unit opens boundary | Reject explicit possessive kinship continuation, not own-age parent statements. |
| AGE2-016 | false-stop | `"I'm 15yo's dad"` | Under18 | None | AGE_UNITS:69 → read_unit:794–803 → claim:660–667 accepts apostrophe after full age unit | Same explicit possessive guard. |
| AGE2-017 | false-stop | `"I'm 12, minutes away"` | Under13 | None | comma_unit:764–770 requires second number; read_unit:786–795 sees comma; strict:819 accepts it | Look through bounded punctuation for explicit non-age unit. |
| AGE2-018 | false-stop | `"I'm 10 (minutes away)"` | Under13 | None | skip_ish:742–754 returns original mark; read_unit:786–795 no unit → strict:819 accepts opening bracket | Inspect parenthesized unit before accepting mark as boundary. |
| AGE2-019 | false-stop | `"I'm 10– 15 min away"` | Under13 | None | digits:707–715 requires both mark and second number joined; range:775–782 requires spaced dash; strict:819 accepts dash | Handle mixed spacing with explicit non-age unit, retain ordinal contrast. |
| AGE2-020 | false-stop (semantic) | `"I'm 12 and 15 minutes away"` | Under13 | None | claim:641 only comma/range → read_unit:786–795 none → strict:822 accepts and | Reject coordinated number plus non-age unit where first number is a non-age estimate; preserve explicit two-age claims. |
| AGE2-021 | false-stop | `"I'm 12 years, older than my wife"` | Under13 | None | read_unit:794–803 EN_BARE → claim:668 → strict:819 accepts comma | Check explicit comparison through bounded punctuation before boundary. |
| AGE2-022 | false-stop | `"I'm not even 13 years older than my wife"` | Under13 | None | under_forms:473–474 → under_claim:494–499 treats any Age unit as open → under_tier:245–249 | Share comparison/duration exclusions with ordinary claims; bare units must not force open boundary. |
| AGE2-023 | false-stop | `"I'm under 13 years into my mortgage"` | Under13 | None | under_claim:494–499 opens EN_BARE → under_tier:245–249 | Same under-claim duration guard. |
| AGE2-024 | false-stop | `"I'm under 12, maybe 15 minutes away"` | Under13 | None | under_claim:486–499 never calls comma_unit:764–770; strict:819 accepts comma | Share comma-unit exclusion in under_claim. |
| AGE2-025 | false-stop | `"tengo 12 años, de experiencia"` | Under13 | None | excluded:855–867 checks DIRECT before skipping marks; after comma only gerund checked | Apply direct duration exclusions after bounded punctuation when explicit duration phrase follows. |
| AGE2-026 | false-stop | `"tengo 12 años y tres meses de experiencia"` | Under13 | None | read_unit:797–802 uses digits on word tres → parse fails; excluded:855–867 sees y (not DIRECT) | Parse month count with number(), including number words, then apply exclusions. |
| AGE2-027 | false-stop | `"I'm 12 years and three months into this remodel"` | Under13 | None | read_unit:797–802 uses digits on three → no suffix; strict:822 accepts and | Parse month count with number() and evaluate boundary after complete duration. |
| AGE2-028 | false-stop | `"soy menor de 13 años de experiencia"` | Under13 | None | menor_forms:599–600 → under_claim:494–499 opens ES_BARE without excluded:855–867 | Use Spanish duration exclusions on menor de N; check phrasing in Spanish review. |
| AGE2-029 | false-stop | `"I'm 12,13,14 on the roster"` | Under13 | None | digits:707–715 consumes 12,13 as decimal → comma_list:758–760 now sees only one comma → strict:819 | Recognize three-number comma runs before decimal consumption; retain 12,5 decimal. |
| AGE2-030 | false-stop | `"Use 'red' paint. I'm 10' from the door"` | Under13 | None | read_unit:790–793 → quoted:807–808 sees old opening quote regardless of closure → strict:819 | Track actual quote pairing, not existence of any earlier opener; preserve accepted quoted-age behavior. |
| AGE2-031 | false-stop | `"I turned 12 on the dial"` | Under13 | None | i_leads:403–415 sets turned → strict:826 accepts on irrespective of continuation | Limit turned-on boundary to birthday/calendar context; preserve on Saturday. |
| AGE2-032 | false-stop (extension) | `"I'm 15 - 10 minutes away"` | Under18 | None | range:780–782 requires larger second number → strict:819 mark | Explicit non-age unit should win even when range descends; keep smaller unrelated count control. |
| AGE2-033 | wrong-tier | `"I'm 16, but actually 12 years old"` | Under18 | Under13 | claim:668 accepts comma → found:619–628 checks immediate but/pero only | Skip bounded clause punctuation before correction and keep explicit correction marker. |
| AGE2-034 | missed-stop | `"I'm 18, but actually 12"` | None | Under13 | tier:235–240 drops 18 → found:619–628 sees comma and stops | Same correction rule, including initial adult claim. |
| AGE2-035 | wrong-tier | `"tengo 16 años, pero en realidad 12 años"` | Under18 | Under13 | excluded:855–867 leaves first claim → found:620 sees comma | Same correction rule in Spanish. |
| AGE2-036 | wrong-tier | `"I'm 16 but actually almost 13"` | Under18 | Under13 | found:623–628 → claim_at:632–634 default context → number:677–683 rejects almost | Parse correction hedges using same lead grammar and N−1 logic. |
| AGE2-037 | wrong-tier | `"I'm under 16 but actually 12"` | Under18 | Under13 | under_forms:470–480 pushes tier only; after_im:466 cannot parse under; found:615–629 never sees continuation | Retain end of under claim and process explicit correction. |
| AGE2-038 | wrong-tier | `"soy un menor de 12 años"` | Under18 | Under13 | menor_forms:589–600 k>j triggers generic Under18 before numeric de branch | Check menor de N before generic article+minor branch. |
| AGE2-039 | code | `"I'm 12 years old and"` | panic | Under13 | read_unit:797–802 calls digits(end+1) at len; digits:696 unguarded t.0[j] | In digits use t.0.get(j)? and enforce Kind::Num; add truncated-input regression. |
| AGE2-040 | code | `"tengo 12 años y"` | panic | Under13 | spanish_leads:517 → claim:644 → read_unit:797–802 → digits:696 | Same checked lookup. |
| AGE2-041 | code | `"I'm 18 years old and"` | panic | None | read_unit:797–802 → digits:696 before tier:235–240 | Same checked lookup; test adult and child. |
| AGE2-042 | wrong-tier | `"tengo 16 años pero en realidad 12 años de experiencia"` | Under13 | Under18 | found:623–628 → claim_at:632–634 default excl=false → claim:665–667 accepts ES_BARE | Carry appropriate Spanish unit exclusion into correction claims; lower only valid ages. |
| AGE2-043 | wrong-tier | `"I'm a minor but actually 12"` | Under18 | Under13 | after_im:435–440 pushes Under18; found:615–629 is not called for minor match | Route generic minor match with end position through correction scanner. |
| AGE2-044 | wrong-tier | `"soy menor de 16 años pero en realidad 12"` | Under18 | Under13 | menor_forms:599–600 pushes under_tier directly; no found:615–629 | Share correction scanner for menor forms. |
| AGE2-045 | control | `"I'm 12 almost 13"` | Under13 | Under13 | strict:824–825 recognizes future hedge → tier:235–240 | Retain as regression control. |
| AGE2-046 | control | `"I'm 13 almost 14"` | Under18 | Under18 | strict:824–825 → tier:235–240 | Retain as regression control. |
| AGE2-047 | control | `"tengo apenas casi 13 años"` | Under13 | Under13 | spanish_leads:509–517 → claim:670 subtracts one | Retain as regression control. |
| AGE2-048 | control | `"nomás tengo 12 años"` | Under13 | Under13 | spanish_leads:505–517 → read_unit:794–803 → tier:235–240 | Retain as regression control. |
| AGE2-049 | control | `"im12yo"` | Under13 | Under13 | lex_token:339–359 separates digit run → i_leads:381 → AGE_UNITS:69 | Retain as regression control. |
| AGE2-050 | control | `"i m twelve"` | Under13 | Under13 | i_leads:383–394 → number:677–683 → strict:815–817 | Retain as regression control. |
| AGE2-051 | control | `"Im 17yrs"` | Under18 | Under18 | i_leads:381 → AGE_UNITS:69 → strict:815–817 | Retain as regression control. |
| AGE2-052 | control | `"tengo 12años"` | Under13 | Under13 | lex_token:339–359 → spanish_leads:517 → AGE_UNITS:71 | Retain as regression control. |
| AGE2-053 | control | `"I'm 16 but actually I'm 12"` | Under13 | Under13 | age_stop:206–218 scans both leads independently | Retain as regression control. |
| AGE2-054 | control | `"I'm 12 😢 my mom isn't home"` | Under13 | Under13 | strict:819 mark boundary | Retain as regression control. |
| AGE2-055 | control | `"I'm\n12"` | Under13 | Under13 | Text::new:253–265 → after_im:466 → strict:815–817 | Retain as regression control. |
| AGE2-056 | control | `"I'm 10 (ish) minutes away"` | None | None | skip_ish:742–754 → NON_AGE:55–61 → claim:646 | Retain as regression control. |
| AGE2-057 | control | `"I'm 15 -ish minutes away"` | None | None | skip_ish:742–754 → claim:646 | Retain as regression control. |
| AGE2-058 | control | `"I'm 10-15 min out"` | None | None | digits:707–715 rejects joined range | Retain as regression control. |
| AGE2-059 | control | `"I'm 10 – 15 min away"` | None | None | range:775–782 → claim:641–642 | Retain as regression control. |
| AGE2-060 | control | `"I'm 1 of 3 owners"` | None | None | claim:656–657 drops unitless number below six | Retain as regression control. |
| AGE2-061 | control | `"I've been here 15 years"` | None | None | i_leads:383–425 does not recognize ve | Retain as regression control. |
| AGE2-062 | control | `"tengo 12 años de experiencia"` | None | None | excluded:855–867 → DIRECT:95–97 | Retain as regression control. |
| AGE2-063 | control | `"tengo 12 años y 3 meses de experiencia"` | None | None | read_unit:797–803 consumes months → excluded:855–867 sees de | Retain as regression control. |
| AGE2-064 | control | `"I'm 12 years and 3 months into this remodel"` | None | None | read_unit:797–803 consumes months → strict:821–826 rejects into | Retain as regression control. |
| AGE2-065 | control | `"my son is 12"` | None | None | no eligible lead in age_stop:206–209 | Retain as regression control. |
| AGE2-066 | control | `"mi hijo tiene 12 años"` | None | None | spanish_leads:505–535 does not match tiene | Retain as regression control. |
| AGE2-067 | control | `"tengo 18 años"` | None | None | tier:235–240 excludes 18 | Retain as regression control. |
| AGE2-068 | control | `"I'm 17 years old"` | Under18 | Under18 | claim:660–670 → tier:235–240 | Retain as regression control. |
| AGE2-069 | control | `"I'm 13 years old"` | Under18 | Under18 | claim:660–670 → tier:235–240 | Retain as regression control. |
| AGE2-070 | control | `"I'm 12 years old"` | Under13 | Under13 | claim:660–670 → tier:235–240 | Retain as regression control. |
| AGE2-071 | control | `"I'm going on 13"` | None | None | HEDGES:25–31 lacks going on; D-6148 explicitly accepts no stop | Keep expected behavior; accepted residuals require separate policy change. |
| AGE2-072 | control | `"casi, tengo 13 años"` | Under18 | Under18 | spanish_leads:506–514 immediate before token is comma; D-6148 explicitly accepts tier | Keep expected behavior; accepted residuals require separate policy change. |
| AGE2-073 | control | `"casi yo tengo 13 años"` | Under18 | Under18 | spanish_leads:506–514 immediate before token is yo; D-6148 explicitly accepts tier | Keep expected behavior; accepted residuals require separate policy change. |
| AGE2-074 | control | `"tengo 13 años casi"` | Under18 | Under18 | spanish_leads:509–514 no pre-number hedge; D-6148 explicitly accepts tier | Keep expected behavior; accepted residuals require separate policy change. |
| AGE2-075 | control | `"I'm 12 y mi mamá no está"` | None | None | strict:821–826 does not include y; TD-INT-61 accepted residual | Keep expected behavior; accepted residuals require separate policy change. |
| AGE2-076 | control | `"my son said, 'I'm 12'"` | Under13 | Under13 | quoted:807–808 recognizes opener → strict:819; accepted reported-speech false stop | Keep expected behavior; accepted residuals require separate policy change. |

## 3. Can't tell

- Exact raw-to-scrubbed outputs for new vectors, especially punctuation/emoji, protected words, and numeric sequences. The review brief forbids Rust execution; verify both direct and scrubbed paths before accepting or rejecting a finding.
- Whether the live HTTP/SMS length limits or thread stack sizes make the recursion and quadratic scan risks reachable at production scale. The detector itself has no length cap in this file. Do not call either a demonstrated remote DoS without testing ingress limits.
- Ambiguous age/duration continuations (e.g. an actual child might state an age then a travel estimate). Do not apply blanket punctuation removal, negation handling or lexical expansions without paired negative vectors. Some misses/false stops are deliberate narrow rules, not silently overridable policy.
- Whether the latest merge, production configuration, T917 scrub changes, or T912 school work differ from this archive. No external repo or deployed system was inspected.

## 4. Pass-by-pass findings and fix ordering

### Pass 1 — positive recognition and requirement trace

`age_stop` scans every position and prefers Under13 (`age.rs:203–219`). That works when separate valid leads are recognized. Weaknesses are local recognition: separator before age/unit, calendar and multiword boundaries, and the placement of under/not forms before hedges. The prior attempt's six range examples and two ish examples were inspected against the updated `range` and `skip_ish` rules; the new guards address those exact shapes. D-6148 explicitly preserves `going on` and the three Spanish casi residuals; these are controls, not reopened failures. The requested `about to turn` variant is a proposed extension because the list has `about to be` and `going to turn`, not `about to turn`. The actual age below six without a unit is deliberately excluded in T898 acceptance, including explicit `my age is 5`; if the owner wants to recognize explicit unambiguous age leads under six, obtain a ruling and add paired count negatives.

### Pass 2 — destructive false stops and tier checks

The highest-risk false positives are explicit possessives, comparisons/durations, punctuation-adjacent units, and Spanish exclusions bypassed by a default correction context. `conversation.rs:304–305,310–317,331–345` shows a positive stop closes the request, cancels current jobs, and Under13 invokes `purge_child`; `web_chat.rs:585–592` shows a false stop can also block pre-code intake. These effects are not hypothetical classifier accuracy metrics; they are code paths, not a live deletion demonstration.

For `under_claim`, reuse the ordinary claim's relevant unit and comparison exclusions, but preserve its separate threshold semantics (`under 13` means Under13, `under 18` means Under18). Fix the possessive guard before accepting full units without a boundary. `range` must retain the prior ordinal/smaller unrelated count repair: only expand descending and mixed-spacing ranges when a real non-age unit proves it. Do not broaden accepted forms indiscriminately.

### Pass 3 — parser safety, tests, complexity

**P0 release blocker — deterministic panic by inspection:** `read_unit` recognizes an age unit then checks `and`/`y` (`age.rs:797`); when that conjunction is the last lexeme, it calls `digits(t,end+1)` (`:798`). `digits` checks joined marks with safe access but then directly indexes `t.0[j]` (`:696`). Here `j == t.0.len()`. The optional `?` does not protect indexing. This applies before tier selection and to adult inputs too. Patch `digits` to obtain a checked Num lexeme before indexing, and audit both callers. For a trailing conjunction the suffix probe must return None, retain the recognized unit and proceed to normal tier handling. Test all truncations of age-unit phrases; use no `catch_unwind` as the primary fix.

**Complexity:** `quoted` scans `(0..k)` on every joined prime (`age.rs:806–809`). Construct a string with `"I'm 12' "` repeated N times, without a spaced opening prime. Each quote check scans a growing prefix; O(N²) in the number of lexemes. Precompute valid open/close quote state in a linear scan; confirm the earlier-quote false stop is fixed too. No actual timing was measured. `phone_run:832–845` scans forward but the inspected usual lead paths cannot repeatedly start inside a contiguous numeric/mark run without another lead; do not assert a proven quadratic defect there. `found:615–629` recurses for each `but actually N` correction; generate a long chain starting `I'm 16` and append ` but actually 16` N times. Recursion depth grows with N; stack exhaustion threshold is unknown. Replace with a loop that advances the end index and aggregates the lowest tier. For both long-input generators use synthetic strings and assert expected tier as well as bounded resource use.

**Functions over 50 lines:** the main detector helpers inspected are all at most 50 physical lines (e.g. `i_leads:379–427`, `claim:638–671`, `spanish_leads:504–536`). No overlength finding raised. `gerund:880–895` slices only after matching ASCII suffixes, so the inspected UTF-8 slicing is at a char boundary; no independent Unicode slicing panic identified. `lex_token:339–359` accepts ASCII digits only; NFKC and selected non-ASCII digit mappings are upstream (`scrub.rs:583–594`). A universal Unicode digit claim is not supported; clarify supported script scope rather than blindly coercing digits.

**Test gaps:**

| ID | Severity | Exact input or generator | Predicted result | Expected result | Evidence | Smallest fix |
|---|---|---|---|---|---|---|
| TG-01 | test-gap | `"I'm 12 years old and"` and `"tengo 12 años y"` | panic | Under13 | age.rs:696,797–802; age_stop_forms.rs:444–451 | Regression tests for unfinished conjunction and every token-prefix truncation of age-unit phrases. |
| TG-02 | test-gap | `"I am 😢 12 years old"` | None | Under13 | age.rs:686; age_stop_forms.rs:448 regex excludes emoji/non-ASCII letters | Add structured Unicode and punctuation generators plus direct and scrubbed exact vectors. |
| TG-03 | test-gap | `"I'm 16, but actually 12 years old"` | Under18 | Under13 | age.rs:620; age_stop_forms.rs:245–261 tests only unpunctuated correction | Add comma, colon, line boundary and both-language corrections; 18→12 and 16→12 cases. |
| TG-04 | test-gap | `"I'm 12 years and three months into this remodel"` | Under13 | None | age.rs:797–802; age_stop_forms.rs:328 covers numeric months only | Pair word and digit counts, both languages; assert duration and actual age contrasts. |
| TG-05 | test-gap | `"I'm a 12-year-old's parent"` | Under13 | None | age.rs:660–667; age_stop_forms.rs:303 third-party test has no first-person lead | Add possessive third-party cases next to full-unit controls. |
| TG-06 | test-gap | `"I'm 12' "` repeated N times | None (assuming no earlier spaced quote) | None, bounded work | age.rs:806–809 | Scaling test at N, 2N, 4N; use deterministic operation count or stable benchmark. |
| TG-07 | test-gap | `"I'm 16" + " but actually 16".repeat(N)` | Under18 if stack survives | Under18, bounded stack | age.rs:615–629 | Iterative scanner, long-chain tests and terminal lower-age claim. |
| TG-08 | test-gap | `"I'm 12\nturn off the water"` | None | Under13 | age.rs:253–265,821–826; scrub.rs:755–765 | End-to-end newline-boundary regression; preserve line breaks without leaking removed material. |
| TG-09 | test-gap | `"I'm 12 years old and"` (SMS and web intake) | panic at age check if text unchanged by scrub | Child stop, no card; appropriate purge | conversation.rs:304–332; web_chat.rs:585; age.rs:696 | Integration test with fake contact, consent, and job state; verify stop and no side effects on adult contrasts. |

### Recommended release gate

1. Fix checked indexing, then run the direct regression tests before broader grammar changes.
2. Fix destructive false stops and lowest-tier arbitration; retain accepted exclusions and add both positive and negative vectors for each rule.
3. Add bounded punctuation/calendar coverage with owner-reviewed policy extensions. Coordinate newline handling with T917; keep school/grade work in T912.
4. Run `cargo test -p askhava-intake age_stop` and `cargo test -p askhava-intake td_int_20_age_rules` as specified, plus the existing child-stop integration suite. Run every table vector directly and after scrub, with actual scrubbed text, actual tier, and expected tier in the result log. Do not count a known residual as a newly fixed defect or claim all tests pass until Rust runs.
5. Check long-input safety under actual ingress limits; verify no panic, no false purge, no missed known own-age stops, and no regression of the prior attempt's exact cases before declaring the child-safety gate ready.

No source files were modified. No Rust commands were run (as instructed in the archive). The report is static analysis and cannot guarantee every possible phrasing was found.
