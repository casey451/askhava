# Coming soon screen for laftly.com

The end of the film, carried on. The little tradesman pushes the second half of the wooden logo home, then knocks it tight with a mallet. "Laftly" lands on the first knock, "Coming soon" on the second, and a small password box waits at the bottom. The right password moves in through the logo to the site; a wrong one shakes the box.

(The first version, a log sliding on code, was dropped: Casey found it fake looking.)

- `soon.html`, `soon.js`: the screen. `o/`: its pictures and fonts.
- `gate.js`, `sw.js`, `build.py`: the lock. The whole site is encrypted (AES-GCM, key from the password, 600,000 rounds). The password is never in these files and must never be committed.
- `python3 build.py <out> / ../site <password file>` makes the folder that goes online. `test_live.py` checks it with a throwaway password.
- `demo.py` makes the private preview, which has its own practice password.

Not live. Limits: the locked files can be downloaded and guessed at offline, so use a long password; and while this repository is public, anyone can read the site's design files here without one.
