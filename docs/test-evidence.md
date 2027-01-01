# Test evidence

What is tested, how, and what the tests do not prove. The counts below describe a December 25, 2026 GitHub run (Arizona time). The later local checks cover a smaller set of journeys.

**In short.** The December 25 run passed with about 7,100 different Rust tests, 7,313 Python tests, 348 browser tests and 1,657 accessibility tests. All of it ran against fake vendors on GitHub's machines. No test has met a real vendor or a real server.

## December 25 baseline

- **Branch checks:** [run 51886083784](https://github.com/casey451/askhava/actions/runs/51886083784), December 25, 2026, 7:47 pm to 8:57 pm, all green. It tested exactly the files `main` got in commit `ca1a49f4`. "The full run" below means this run and its [accessibility run](https://github.com/casey451/askhava/actions/runs/51886083963). The simulation last ran in full an hour earlier, in [run 51877361756](https://github.com/casey451/askhava/actions/runs/51877361756), since the later change touched nothing it reads.
- **On `main` itself:** [nightly run 50501981437](https://github.com/casey451/askhava/actions/runs/50501981437), December 19, 2026, green, on commit `55153853`. Of the last 15 nightly runs, 10 were green and 5 red.

## What is tested, and how much

| Kind | What it checks | Passed in the full run |
|---|---|---|
| Rust, one module's own code | Fee tiers, license rules, quiet hours, wording rules | 2,764. Of these, 1,075 are example messages for one rule, stopping when the writer is a child |
| Rust, the served app | Pages, sign-in, refusals and the programs | about 560 |
| Rust, several modules together | Whole flows, most on a new PostgreSQL database per test | about 3,590 |
| Rust, security | Who may see what, forged webhooks, tokens, headers | 220 |
| Rust, backup and restore | An export restored on the same machine | 3 |
| Python, wording and documents | Required and banned words in pages, texts and legal drafts | 3,302 collected |
| Python, fake vendors | Each fake in `stand_ins/` against the vendor's written interface | 259 collected |
| Python, simulation and speed tools | The simulation (`twin/`) and the benchmark scripts | 74 collected |
| Python, build tools | The build robot and check scripts. **These test nothing in the product** | 3,700 collected |
| Browser journeys (Chromium) | 63 files. Four full journeys run from the first step to the last | 348 |
| Accessibility (Chromium) | 18 files: automatic rules at three widths, and keyboard use | 1,657 |
| Simulation of the business | 11 scenarios, 5 seeds each, using the app's own fee and matching rules | Passed: 342 broken rules counted, all on the list of allowed exceptions in `twin/waivers.json` |

**How the counts were made.** The Rust log says 10,410 passed. Do not quote that number. 51 test files compile the whole server crate into themselves, so its 63 tests run again in each: 3,213 repeats. About 50 more come from other shared files. Taking both out leaves about 7,100. 3 Rust tests are marked "ignored" and 22 of the 7,335 Python tests were skipped. No browser test is skipped, and a failed one is never retried.

## Branch coverage

Share of the code's yes-or-no branches that the Rust tests take, from the full run. **Total: 85.8%.** The check fails below 82%, or below 95% in payments, privacy or licensing. Browser tests and the security and restore tests are not counted, so some low figures are understated.

| 90% and over | 80% to 90% | Under 80% |
|---|---|---|
| licensing 96.3, privacy 96.1, ops 96.0, payments 95.6, quotes 92.9, jobs 92.6, core 92.2, ai 91.2, businesses 91.2, picks 90.7, calls 90.5 | catalog 89.0, messaging 88.8, intake 87.5, adapters 82.5, portals 81.1, recovery 81.0 | **site 70.3, server 56.6** |

These files matter for money or privacy and are low. Raising them is not done yet:

| File | What it does | Covered |
|---|---|---|
| `app/server/src/offdb_stream.rs` | Copies the audit record off the database | 33.3% |
| `app/server/src/inbound_text.rs` | Takes in every text | 44.5% |
| `app/adapters/src/signatures.rs` | Checks that a webhook is genuine | 57.1% |
| `app/portals/src/job_release.rs` | Gives the business the homeowner's name and address | 58.8% |
| `app/server/src/business_contacts.rs` | Business contact details | 70.0% |
| `app/portals/src/confirm_pay/` | The page where a business pays, measured when it was one file | 76.3% |

## Do the tests notice a broken rule?

Both from the December 19 nightly:

- **Planned breaks:** 83 deliberate faults in the fee, license, quiet-hours, consent and card rules. Tests caught all 83. A branch that touches those rules runs its own share again.
- **Automatic breaks:** 441 small changes to five rule files. 363 caught, 53 did not compile, 1 ran out of time, **24 missed**: messaging 11, intake 8, quotes 5. Nobody has gone through the 24. This result is a report only and blocks nothing.

## How `main` is covered

- Tests run on a branch, not on `main`. Four checks must pass before a merge: `Ci`, `Ally` (accessibility), `Twin` (simulation) and `Governance` (the project's change rules). The branch must hold the newest `main`.
- A merge squashes the branch into one commit. For all 114 commits from the December 19 nightly to `570a880f`, the files on `main` are identical to the branch's and all four checks passed there.
- **A green check can be a short one.** A job skips its heavy steps when the change can't affect them, or when the same files already passed. A change to documents alone finishes in under 10 minutes.
- **The nightly run on `main` has been switched off since December 19.** Until it is back on, nothing repeats the full set of planned and automatic breaks.
- **Marks on the newest commit of `main` mislead.** The test results sit on the branch's commit, so `main` shows none. It can show a red `governance-runner`: that job judges some other branch, and GitHub pins it to whatever is newest on `main`. Open the pull request to see the real result.

## How long the checks take

Minutes per job, in successful runs that did the heavy steps, December 19 to 25. The jobs run side by side, so a full run takes about 65 to 75 minutes.

| Job | Usual (median) | Range | In the full run |
|---|---|---|---|
| Checks (build, most Rust tests) | 44 | 26 to 77 | 69 |
| Coverage | 46 | 26 to 73 | 63 |
| E2e (browser journeys) | 62 | 58 to 70 | 62 |
| Lint and slow tests | 32 | 20 to 53 | 52 |
| Ally (accessibility, last 50 runs) | 28 | 25 to 36 | 30 |
| Python | 7 | 5 to 10 | 8 |

## Tests that fail by chance

Of 1,000 `ci` runs from December 9 to 25, 21 failed on a test and then passed on the same commit. In 16 of the 21 it was a browser journey. Fixing them is not done yet.

| Test | Runs it failed in |
|---|---|
| `tests/e2e/j2_full_variants.spec.ts`, four different cases | 5 |
| `tests/e2e/sentinel.spec.ts`, the full first journey with privacy scans | 4 |
| `tests/e2e/j1_full_variants.spec.ts`, the Spanish homeowner | 3 |
| `tests/e2e/sentinel_j4.spec.ts`, the outage journey with privacy scans | 2 |
| `sec_033_planted_sentinels_appear_only_on_their_one_page` in `browser_tamper.rs` | 2 |
| One each: `owner_security`, `intake_order_paths` and `j1_j2_web_email` (browser), `business_texting_switch.rs`, `owner_auth_limits.rs`, `tests/test_ci_proven.py` | 6 |

One run failed in two of these, so the list adds up to 22.

## Local checks on December 26 (Arizona time)

With worker processing slowed down, five browser groups each passed 30 completed runs. These covered owner sign-in, the homeowner journey with its privacy checks, the Spanish homeowner journey, the PICK-046 case and the outage journey. The 150 runs contained 240 passing tests. An earlier homeowner run failed because a required message had not been sent. The test now confirms delivery of the call notice before advancing the clock and checks that the queued reminder expires when the homeowner closes the job.

The keyboard-only paid and declined flow passed five times in the Chromium version pinned by Playwright. A separate run in the system browser failed the reverse-tab check during sign-up. This difference still needs investigation. The local checks used fake services.

## Local checks on December 27 (Arizona time)

On the [reviewed code](https://github.com/casey451/askhava/commit/2973561080e21ca8023c4638ee2fc7d15cddc696), all 2,808 library tests passed across 23 packages. Another 575 tests passed across the 20 integration suites affected by the changes. The integration run included manual and automatic payment replays with a fake payment provider. The documentation suite passed 3,326 checks and skipped eight. These are separate runs, so their counts should stay separate from the December 25 baseline.

To reproduce those results, use PostgreSQL 16 client tools as well as a version 16 server. Check `psql --version` and `pg_dump --version` before running recovery tests. For texting hours, Jiff can read the host time-zone database before its bundled copy. The Saskatchewan test failed with host data 2026c and passed with 2026e from the locked Jiff dependency. On a host with older data, point `TZDIR` at an up-to-date zoneinfo directory.

Later local checks covered a separate set of fixes. The English and Spanish quote tests distinguish a firm price with no trip fee from an estimate made on site. The deletion tests covered delayed photos and email writes, including a new upload after deletion. The payment tests used fake disputes and refunds. These checks do not verify the behavior of live accounts.

## What the tests do not prove

- **That any vendor works.** Twilio, Stripe, Resend, Lob, Claude, the license lists and file storage are fakes, written by the same AI that wrote the product. Stripe's own mock server is used too, and it is also a fake. If a fake is wrong, the tests agree with it.
- **That it runs on a server.** Nothing has been deployed. The restore tests run on one machine.
- **That it is fast or takes load.** There is no load test. Page timing figures are report-only. Layout checks can fail the build. The route benchmark did not run on GitHub until December 26, 2026, because Ubuntu's own `perf` module started in its place. It is repaired, and like the page-speed test it only reports: at most 10 users at once, a debug build, and the business portal is measured only at its sign-in refusal.
- **That the payment page works in every case.** The browser tests in `confirm_pay.spec.ts` load the served page and script, then simulate Stripe and the server's payment replies. The tests in `confirm_served.spec.ts` also submit to the server with a Stripe stand-in. A few accessibility checks also load rendered templates, not served pages (`capability_setup.spec.ts`, `emergency_switch_after_hours.spec.ts`).
- **That a feature is connected.** Some tested code is called by nothing yet: see [status.md](status.md). A few tests only look for a line in the source (`short_lived_purge.rs` has one).
- **Other browsers, phones or screen readers.** Only Chromium is used.
- **That the words are right.** No lawyer or native Spanish speaker has checked them.

## Run them

[tests/README.md](../tests/README.md) has the command for each kind, and the [README](../README.md) says what to install. For one module: `make test MODULE=payments`. For most of it, on Debian or Ubuntu: `make check`.
