# Buyer's guide

December 26, 2026. For someone deciding whether to take over Laftly, and the engineers advising them. Each question has one place to look, or says "not done yet". Nothing here is legal or tax advice.

## What it is, and what it isn't

Laftly passes a homeowner's repair request to local businesses in Lake Havasu City, Arizona. The chosen business pays $25, $75 or $199 by job size when it confirms. [The fee rules](spec/fees.md) exempt eligible first wins, qualifying repeat customers and certain job types.

What exists is the software, its tests and its written rules. There are no customers, no income, no running service, no vendor accounts and no company yet. The product is unfinished: [status.md](status.md) says exactly what works and what doesn't.

## What a buyer can verify today

Run the [demo](../README.md#see-it-running) to inspect sample jobs and quotes. Compare those examples with the [browser tests](test-evidence.md) and the [list of remaining integration gaps](status.md#built-with-gaps-in-how-the-parts-are-reached-or-used). Before relying on the operating costs or recovery plan, ask for a hosted trial, a restore on a second machine and results from the actual providers. None of those trials has happened yet.

## Where to look

| Question | Answer |
|---|---|
| What works, what is missing, what could go wrong? | [status.md](status.md) |
| How is it built? | [Four pictures](architecture/pictures.md), then [the full design](architecture.md) and [every database table](architecture/03-tables.md) |
| What must it do? | [The requirements](spec/index.md), one numbered line each |
| Can I run it? | Yes, on your own computer. `make demo` fills it with fake businesses, quotes and jobs and prints links to the pages: [README](../README.md), "See it running" |
| How is personal data protected? | [Security overview](security-overview.md): one page on what is protected, by what, and what hasn't been done. Behind it are [the contact vault](architecture/08-contact-vault.md) and [the threat model](threat-model.md) |
| Has an outsider tested its security? | Not done yet |
| How does someone report a security problem? | [SECURITY.md](../SECURITY.md). A private channel on GitHub is not done yet |
| How well is it tested? | [Test evidence](test-evidence.md): results, coverage, weak spots and what the tests don't prove. [tests/README.md](../tests/README.md) says where each kind of test is |
| How do I deploy it? | [Deploy guide](deploy.md): written, never tried on a host. A live start is blocked until file storage is built |
| How do I restore it? | [Runbook section 8](runbook.md). Tested locally. The command ran once by hand. Uncertain text deliveries stay on hold, with no owner control to release them yet. No rehearsal on a real host yet |
| How is it run day to day? | [Owner guide](owner-guide.md) and [runbook](runbook.md), both written for a live service that does not exist yet |
| What would I watch, and what happens if the owner is ill? | [Deploy guide section 7](deploy.md) and [runbook section 12](runbook.md). No outside monitor and no second person yet |
| Have a lawyer and a Spanish speaker checked the words? | Not done yet. The [legal drafts](legal/README.md) say so on their first line, and the [account checklist](account-checklist.md) lists what each must read |
| What license covers this code? | Not done yet: the owner hasn't chosen one |

## Third-party software and licenses

- **Rust libraries:** 532 packages in `Cargo.lock`, each under a permissive license or MPL-2.0. The allowed list is in [`deny.toml`](../deny.toml), and the checks fail on anything else. Five MPL-2.0 packages (the `webauthn-rs` family) handle passkeys.
- **JavaScript packages:** used only to build and test. None are in the production image. They are MIT, Apache-2.0, BSD, ISC, BlueOak and MPL-2.0.
- **Fonts:** Gelasio and DM Sans, under the SIL Open Font License. The license texts are beside the served files, in `app/site/static/fonts/`.
- **Photos:** the two home page photos were made by AI as placeholders and must be replaced before launch.
- **License texts:** [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) lists the 336 Rust packages compiled into the programs, with each license text the author published. 14 have none in their package. The page is made by a script, and the checks fail when it is out of date.

## Outside services and running costs

None of these has been used for real. Every price is on record in this repository, was written down in October or November 2026, and has not been checked with the vendor since.

| Service | Used for | State of the code | Price on record |
|---|---|---|---|
| Railway, or Render | Hosting and database | `Dockerfile` only | About $20 to $35 a month, test and live together |
| Backblaze B2 | Backups, photos, audit copy | Not built | Not recorded |
| Twilio | Texts, masked calls, sign-in codes | Built, tested with a fake | $0.0083 a text plus about $0.004 carrier fee; $1.15 a month per number; calls $0.0085 in and $0.014 out a minute; $0.05 a code; texting registration $19.50 once and $1.50 a month |
| SendGrid | Codes by email, through Twilio | Pending [account and setup in Twilio Verify](account-checklist.md#sendgrid-for-twilio-verify-email-test) | Not recorded |
| Stripe | The introduction fee | Built, tested with a fake | 2.9% + 30¢ a charge, $15 a dispute |
| Resend | Outgoing email. Incoming is not built | Built, tested with a fake | Free to 3,000 emails a month (100 a day), then $20 a month |
| Anthropic (Claude) | Reads job text with contact details removed | Built, tested with a fake | $0.10 in and $0.50 out per million tokens (Haiku 5.5) |
| Lob | Mailed identity letters | Built, not connected | About $1.06 a letter |
| Sentry, UptimeRobot | Error reports, outside uptime check | Sentry built; UptimeRobot needs no code | Free plans assumed |
| State and city license lists | Checking licenses | Built, tested with files | Public data |
| Cloudflare, domain registrar, company mail | laftly.com | None | Not recorded |
| GitHub | Code and checks | In use | Free while the repository is public |

There is no checked monthly total. The owner's target is about $150 a month in fixed costs, not counting the AI used to build it.

## Handing over ownership

A full plan for this is not done yet. The [owner guide](owner-guide.md) has a "Taking over" section for the login and settings, written and never tried. These would have to move, be recreated or be replaced. Every line is "not done yet":

- The code, its history and a written statement of who owns it. The company named on the pages, Laftly LLC, is not formed yet.
- The name: no trademark search is on record.
- The domain laftly.com and its DNS.
- The GitHub repository, which sits in a personal account and still has the old name `askhava`, with its access tokens. Revoke the old ones.
- Accounts at each service above. None is recorded as set up yet, so a buyer may simply open their own.
- Every key and password: make new ones rather than passing the old ones on. The [runbook](runbook.md) lists every key in section 9, which service holds it and how to make a new one.
- The owner login. The app allows one owner, so the new one replaces the password, sign-in methods and paper codes.

## What changes in the product at a sale

- The home and business pages (English and Spanish) and the business terms describe the current owner personally and name Laftly LLC. A new owner must rewrite them. The rules are WEB-021 and WEB-022 in `docs/spec/website.md`, and tests hold the wording in place.
- Alerts, the safety call and owner email go to addresses and numbers kept in settings.

## How it was built

- **AI sessions wrote nearly all the code and tests**, from a written specification, starting in October 2026. The owner set the rules and made the business decisions. The commit history shows no outside contributor. GitHub shows most commits under the owner's name, whoever or whatever wrote them.
- **Which tools had access:** Anthropic's Claude Code, on cloud machines and GitHub Actions, could read and change the repository. Other AI tools (ChatGPT, Codex, Hermes, DeepSeek, Grok, Freebuff and Cursor) did research, reviewed designs, read the code for bugs and wrote some fixes, and some could push branches of their own. The [vendor list](compliance/asset-data-vendor-inventory.md) says what each could do. The project's rules gave no tool a live vendor key, a hosting key or a real person's data, and everything here is fake data.
- **How a change got in:** a numbered task, a separate AI review, and automated checks before each merge. No review by a human engineer is on record.
- **Checks run only on branches named `claude/**`** (and Dependabot's). A branch with any other name gets no checks, so it can't be merged. [CONTRIBUTING.md](../CONTRIBUTING.md) has the steps.
- **Where the build history lives:** `kit/` and `runner/` (task plan and build runner), `sources/` (original documents), `docs/decisions.md` (every decision, to search and not to read), `docs/handoff/`, `docs/reviews/`, `docs/audit/`, [`docs/archive/`](archive/README.md) (old papers) and the branch `claude/kit-state`. You don't need any of it to understand or run the product.
