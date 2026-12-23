# Laftly

Laftly (laftly.com) helps homeowners in Lake Havasu City, Arizona get quotes from local businesses without handing out a phone number. A homeowner describes the job once, by text or web chat. Businesses that do that work send quotes, and the homeowner compares them on one page. When a chosen business confirms, it pays an introduction fee of $25, $75 or $199 by job size. Homeowners never pay.

Laftly is not live yet. This repository holds fake data only and no secrets.

## See it running

You need Docker, Rust ([rustup](https://rustup.rs)), Node 26, Python 3 and `make`.

```bash
make run
```

Open <http://localhost:3000>. The first build takes several minutes. Press Ctrl+C to stop.

Every start gives you an empty database and fake versions of the texting, payment and email services, so nothing real can be sent or charged. The public pages, the request page and the sign-up and sign-in forms open straight away. Account pages ask you to sign in, and a new database has no accounts.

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
| Find your way around, as a person or an AI agent | [AGENTS.md](AGENTS.md) |
| Make a change | [CONTRIBUTING.md](CONTRIBUTING.md) |
| Know what the product must do | [docs/spec/index.md](docs/spec/index.md) |
| See the design in four pictures | [docs/architecture/pictures.md](docs/architecture/pictures.md) |
| Understand the design in full | [docs/architecture.md](docs/architecture.md) |
| Run the live service | [docs/owner-guide.md](docs/owner-guide.md), [docs/runbook.md](docs/runbook.md) |
| Pick up the build where it stopped | [docs/CONTINUE-HERE.md](docs/CONTINUE-HERE.md) |

The GitHub repository keeps its old name, `askhava`, for now. It is public only to avoid build costs and becomes private when the build is done.
