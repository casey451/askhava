# Coming soon screen for laftly.com

A log is traced, cut and dropped home; then it lifts, light comes through the gap, and the password box is waiting there. The right password drops the log and opens the wall onto the site. A wrong one springs back.

- `soon.html`, `soon.js`: the screen. `o/`: its pictures and fonts.
- `gate.js`, `sw.js`, `build.py`: the lock. The whole site is encrypted (AES-GCM, key from the password, 600,000 rounds). The password is never in these files and must never be committed.
- `python3 build.py <out> / ../site <password file>` makes the folder that goes online. `test_live.py` checks it with a throwaway password.
- `demo.py` makes the private preview, which has its own practice password.

Not live. Limits: the locked files can be downloaded and guessed at offline, so use a long password; and while this repository is public, anyone can read the site's design files here without one.
