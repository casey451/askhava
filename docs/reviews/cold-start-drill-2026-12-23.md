# Cold-start drill, December 23, 2026

Fable's ruling: test the guides before rewriting any, then fix only the top three causes. This is not T171, the official drill at the end of the build.

**Method.** A fresh Claude Sonnet agent got a local copy, `AGENTS.md` and one plain request. It could not push, compile Rust or use a database, so no Rust it wrote was compiled or tested here. "Read" is the tool output, in tokens at four characters each, before its first edit; the target of 25,000 comes from the December 21 readiness report written for Casey, which is not in this repository.

| Request | Read, first run | Read, after the fixes |
|---|---|---|
| Change the $75 fee to $80 | 44,000 | not repeated (over an hour) |
| Reword the ZIP question, in both languages | 38,000 | 15,000 |
| Add a setting with a range | 48,000 | 47,000 |
| Treat a hissing gas meter as an emergency, in Spanish too | 38,000 | not repeated: it became D-7628 |
| Store when a business last saved its services | 34,000 | 40,000 |

Every run found the right files and followed the rules it knew of.

**Top three causes, and the fix**

1. No document an agent opens first named `CONTRIBUTING.md`, the short path for a direct request. The operating manual told an unsure session to change nothing. `AGENTS.md` and the manual now send a direct request there, and it says what to skip, how to number a decision and what to run without a database.
2. `AGENTS.md` named the wrong check for moved line citations. Corrected.
3. The fee, setting and text recipes left places out. Completed.

After the second runs, whose reading was mostly code, the setting and migration recipes also gained an example to copy. That has not been measured.

**Found along the way:** "huele a gas" got the 911 text in English. Fixed as D-7628.

**Left for the official drill (T171):** the setting and migration changes are still over 25,000 tokens.
