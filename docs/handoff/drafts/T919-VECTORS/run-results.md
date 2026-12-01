# T919-VECTORS run results (overseer, Dec 1 2026 ~04:30Z; separate target dirs per tree)

Files: `append_second_review_vectors.rs.txt` (ChatGPT, 51 rows, 102 tests) and `append_third_review_vectors.rs.txt` (overseer, round-3 reviewer phrasings v052-v062, 11 tests), appended to `app/intake/src/tests/age_stop_review_false_stops.rs`. Command: `cargo test -p askhava-intake --lib review_vectors`.

| Tree | Result |
|---|---|
| main f52f113d | 97 pass, 16 fail. Every stop row except v019 and v020, and all 11 round-3 rows, pass. 14 failures are None controls (false stops main still makes): v003 v004 v015 v025 v026 v033 v034 v039 v040 v041 v046 v047 v049 v050. **v019 and v020 are missed stops on main**: "I'm 12 years and 3 months old" and "tengo 12 años y 3 meses de edad" return (None, None) directly and after scrub; expected Under13. |
| wip T919-a3 15cd2749 | 102 pass, 11 fail: all round-3 rows v052-v062 return a missed stop (reviewer 3 confirmed). |

Under D-6237 (T919 narrowed to tiers) T919 copies every stop row as a pin and must make v019 and v020 stop (adding a stop is in scope); the None controls go to the follow-up task T934.
