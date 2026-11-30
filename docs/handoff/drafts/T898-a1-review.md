# T898 attempt 1: the reviewer's findings (D-6159)

Attempt 1 (Nov 30, 13:04Z to 13:49Z) was never handed in: its `--after` hit `state_invalid` when D-6144 raised the lanes to 2 while it ran on a lanes-1 checkout. Nothing was pushed and no attempt was counted. Its second reviewer had already found two defects in the fix-round head `093afee57`. They are copied below so the retry does not repeat them. **The goal, acceptance and TD rows win over this note.**

---

I found two problems in the fix round (commit 093afee57), so T898 is not approved. One makes the age stop miss real children; the other wrongly stops adults.

Head reviewed: `093afee57613704a203d03901063fe3b1f8831fb`.

**What checks out**
- `cargo clippy -p askhava-intake --all-targets` and `cargo test -p askhava-intake` both pass (164 tests).
- No TODOs or commented-out code. Clippy's 50-line function limit is set to deny and passes.
- `rules.rs` keeps only the one `pub use`. `in_school` moved unchanged. NOTES.md, the crate CLAUDE.md and D-6147 to D-6151 are updated.
- The fixes from the last review hold:
  - Spaced ranges ("I'm 10 – 15 min away", "im 15 -20 min out") stay requests.
  - "I'm 13 (almost 14)" stops as Under18.
  - "I'm a minor league umpire" stays a request.
  - "I'm 12 - sorry", "I'm 12 ~ sorry", "I'm 12 -- my mom is at work", "I'm 12 – my AC broke", "I am 11 - help", "I'm 12 :(" and "I'm 12, 13 next month" all stop as Under13.

I checked these by calling `age_stop` from a throwaway test file, which I then deleted; the tree is clean and nothing was committed.

**Findings**

1. **The new range check misses real children** (`app/intake/src/age.rs:735`, `range`). After a spaced `-`, `–`, `—`, `/` or `~`, it treats anything that reads as a number as the second half of a range. That includes ordinals like `7th`, `2nd` and `1st`, a `#`-led number, and a smaller count. So the claim drops and no stop happens for:
   - "I'm 12 - 7th grade"
   - "I'm 14 / 9th grade"
   - "I'm 12 - 2nd time asking"
   - "I'm 12 —1st time texting"
   - "I'm 12 - #1 problem is the ac"
   - "I'm 12 - 3 kids home alone"

   Before this fix round, a standalone mark counted as punctuation, so I expect these stopped then. That is from reading the code; I did not run the old commit. **Fix:** count a range only when the second token is a plain number (nothing joined, or a joined non-age unit like `15min`), not one that starts with `#`, and larger than the first. Add these as stop vectors.

2. **`opens_punct` stops adults** (`app/intake/src/age.rs:744`). A word that opens with a bracket or dash is treated as a boundary even when it is a hedge on a time:
   - "I'm 10 (ish) minutes away" comes back Under13, which deletes an adult's request.
   - "I'm 15 -ish minutes away" comes back Under18.

   The joined form "15-ish" is handled correctly. **Fix:** don't treat it as a boundary when the stripped word is `ish` or a non-age unit, or when a non-age unit follows the closing bracket. Add these as stay vectors.

A less clear case I'm not counting as a finding: "I'm 9 - 10 in june" is read as a range and stays a request. The spec treats digits joined by a hyphen as no age, so that is acceptable.

REVIEW-VERDICT: FINDINGS
