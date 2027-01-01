# Laftly

Laftly (laftly.com) helps homeowners in Lake Havasu City, Arizona get quotes from local businesses without handing out a phone number. A homeowner describes the job once, by text or web chat. Businesses that do that work send quotes, and the homeowner compares them on one page. When a chosen business confirms, it pays an introduction fee (7% of the quote, $25 minimum, $299 maximum) unless a [fee exemption](docs/spec/fees.md) applies. Homeowners never pay.

## Where it stands

Laftly is unfinished and has never been live. The main journeys work on one computer against fake versions of every outside service, and automated tests cover them. No real vendor or server has been tried. [docs/status.md](docs/status.md) lists what works, what is missing and the known problems. This repository holds fake data only and no secrets.

## See it running

You need Docker, Rust ([rustup](https://rustup.rs)), Node 26, Python 3.12 or newer and `make`. The app builds on your computer. On Debian or Ubuntu, install `build-essential`, `pkg-config` and `libssl-dev` too.

```bash
make demo
```

This starts Laftly with made-up people already in it, then prints links to open: a homeowner's request with three quotes, a pick waiting for the business to confirm, a confirmed and paid job, a business's portal and billing, and the owner's pages. Each link signs your browser in as that person. The first build takes several minutes, and filling in the demo can take another three minutes while the fake emails arrive. Use Chrome, Edge or Firefox (tried only in Chromium so far). Press Ctrl+C to stop.

The script, [dev/demo.py](dev/demo.py), signs up the businesses, asks for the quotes and picks through the real pages. Nothing is written straight into the database.

To start with nothing in it instead, run `make run` and open <http://localhost:3000>.

Both commands start with a new database and fake versions of the texting, payment and email services, so nothing real can be sent or charged. After `make run` the public pages open straight away. That database has one account, the owner's, and no businesses, so a homeowner's request ends with "We don't cover plumbing jobs yet" until a business has signed up.

### Run the checks

Use `make test MODULE=payments` for one module. For the full local check, install the two Python packages in an active virtual environment with `python3 -m pip install -r requirements-dev.txt`. Allow more than an hour and about 35 GB of disk. GitHub runs the full set.

Run `make check` only on Debian or Ubuntu with a dedicated PostgreSQL 16 test cluster. It uses `sudo -n` (no password prompt) to start the local `16/main` cluster if needed. On the default server at port 5432 it creates the `laftly_ci` database and roles if missing, resets the `laftly_ci` superuser password and grants it the application and migration roles on every run. Those changes remain after the checks finish.

### Try it

These are the steps by hand, after `make run`. No phone or inbox is needed. The fakes show what was sent:

- **Codes:** `http://localhost:4010/_stand_in/twilio/code?to=%2B19285550142` shows the newest code for +1 928 555 0142. Put any phone (`%2B1` and ten digits) or email address after `to=`.
- **Emails:** <http://localhost:4010/_stand_in/resend/emails>. Links in them start with `https://laftly.com`. Change that part to `http://localhost:3000`.

1. **Sign up a business** at `/b/signup`: "Example Plumbing Co", ROC license `ROC100001`, any made-up email, and tick "Plumbing repair" and the consent box. The phone code goes to 928-555-0142. The next code comes by email.
2. **Sign in** at `/b/sign-in` with that email. Open the emailed link, then look up the code by email address. Choose the jobs and tick Lake Havasu City.
3. **Ask for a quote** at `/request`: "My kitchen faucet is dripping", a made-up number such as 928-555-0177, ZIP 86403. Answer the questions, give a fake name and address, and send `SEND`.
4. **See the job card** at `/b/jobs/1001` as the business. "Send a quote" opens the quote form, as the link in the job card email does. That email waits until 8 a.m. Arizona time if you do this at night.
5. **Open the owner's pages** at `/owner/sign-in`. `make run` prints a new password and an authenticator secret each time it starts. Add the secret to any authenticator app as a setup key, and the app shows the code to type. Then open `/owner/health`, `/owner/money` or `/owner/scorecard`.

By hand, the journey stops at payment: the card form comes from Stripe itself and needs real Stripe test keys, which this copy does not have. A job with no fee, like the waiting one in the demo, can be confirmed without a card. For the paid job the demo sends the fake card itself, and the browser tests in `tests/e2e/` cover that step too. Code requests are limited, so restart if codes stop coming.

## How it fits together

```mermaid
flowchart LR
    H[Homeowner] -->|text or web chat| W[Web app]
    B[Business] -->|email links and portal| W
    O[Owner] -->|owner portal| W
    W <--> D[(PostgreSQL)]
    K[Worker: timers and messages] <--> D
    W --> A[Adapters]
    K --> A
    A --> V[Twilio, Stripe, Resend, Claude and others]
```

1. **Request:** `intake` asks what is needed and hides contact details before any AI reads the text.
2. **Match:** `quotes` sends a job card to every business that does the work and serves the town.
3. **Compare:** quotes appear on the homeowner's private page as they arrive.
4. **Pick:** `picks` tells the chosen business, which confirms and pays through `payments`.
5. **Connect:** only then does the business get the homeowner's first name and job address. It calls through a masked number, or emails if the homeowner chose that.

The app is written in Rust: one web program, one background worker and one PostgreSQL database. Each folder in `app/` is a separate module with its own guide.

## Where to go next

| You want to | Read |
|---|---|
| Know what works and what doesn't | [docs/status.md](docs/status.md) |
| Decide whether to take it over | [docs/buyers-guide.md](docs/buyers-guide.md) |
| Find your way around, as a person or an AI agent | [AGENTS.md](AGENTS.md) |
| See how well it is tested | [docs/test-evidence.md](docs/test-evidence.md) |
| See how it protects people's data | [docs/security-overview.md](docs/security-overview.md) |
| Report a security problem | [SECURITY.md](SECURITY.md) |
| Make a change | [CONTRIBUTING.md](CONTRIBUTING.md) |
| Know what the product must do | [docs/spec/index.md](docs/spec/index.md) |
| See the design in four pictures | [docs/architecture/pictures.md](docs/architecture/pictures.md) |
| Understand the design in full | [docs/architecture.md](docs/architecture.md) |
| Put it on a server (never tried yet) | [docs/deploy.md](docs/deploy.md) |
| Run the service, once it is live | [docs/owner-guide.md](docs/owner-guide.md), [docs/runbook.md](docs/runbook.md) |

## What is in this repository

AI sessions built Laftly from a written plan, and their working papers are kept here beside the product. You can ignore the second row unless you restart that build.

| | Folders and files |
|---|---|
| **The product** | `app/` (the code), `migrations/` (database), `tests/`, `docs/spec/` (requirements), `docs/catalog/` and `docs/legal/` (loaded by the app, so don't move them), `stand_ins/` (fake vendors), `twin/` (a simulation of the business), `dev/`, `perf/`, `schemas/`, `scripts/` and `requirements-dev.txt` (checks) |
| **How it was built** | `kit/` and `runner/` (task plan and build robot), `sources/` (original documents), `BUILD_BRIEF.md`, `docs/decisions.md`, `docs/handoff/`, `docs/reviews/`, `docs/audit/`, `docs/pilot/`, `docs/archive/` (old papers), and `tests/test_*.py` (tests of the build robot and the checks) |

The automated build was resumed on December 31, 2026. [docs/CONTINUE-HERE.md](docs/CONTINUE-HERE.md) is its operator's log.

The GitHub repository keeps its old name, `askhava`, for now. It is public only to avoid build costs and becomes private when the build is done.
