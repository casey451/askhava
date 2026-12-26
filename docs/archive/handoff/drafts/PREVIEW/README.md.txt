# Laftly — private local preview

This is an **unverified first preview build**, not a release. See GAPS.md before treating it as ready. No production account, actual payment, real SMS, or live deployment is needed.

## 1. Install Docker Desktop

- Windows: install Docker Desktop and use Linux containers (WSL 2). Start Docker Desktop, then open PowerShell. 
- Mac: install Docker Desktop for your Mac's processor, start it, then open Terminal. Native Apple Silicon image availability has not been checked.
- Give Docker adequate disk space and memory. The first build has to download images, Rust crates and npm packages and compile the app. **Allow roughly 10–20 minutes or longer** depending on the computer, network and cache. These initial downloads require internet; the running preview containers use an isolated internal network.

## 2. Start it

Unzip the entire delivered archive. Open a terminal in the `repo/preview` folder. Copy the password file once:

Windows PowerShell:

```powershell
Copy-Item .env.example .env
```

Mac Terminal:

```sh
cp .env.example .env
```

Then the same command on either computer:

```sh
docker compose up --build
```

Leave that terminal open. Once the logs say `Preview ready`, open **http://localhost:8080**. Browser password prompt: username `preview`, password `laftly-preview-only` (or whatever you put in `.env`). Do not use a real password. Use `localhost`, not a LAN IP or `127.0.0.1`. Only local ports 8080 and 8090 are published. The app, fake provider server, database and worker are not published directly.

## 3. Click around

Open **http://localhost:8090** in another tab (same gateway credentials). This is the fake phone and email inbox, seeded-job directory and demo login panel. Refresh after sending messages or requesting a code. The public homepage has the current repository's web chat and navigation.

- **Owner:** visit http://localhost:8080/owner/sign-in. Enter `Fictional preview owner 2026!`. Copy the six-digit authenticator code from the fake phone. It is a real TOTP computation over a locally generated fake secret, not a Twilio code. It changes every 30 seconds; a previously used code may be rejected. Wait for the next code if needed.
- **Homeowner:** visit http://localhost:8080/h/sign-in. Use Zelda Test `+19285550176`, Robin Sample `+19285550177`, or Dana Example `+19285550178`. Request a code, refresh the fake phone and use the displayed Verify code.
- **Business:** visit http://localhost:8080/b/sign-in and use `business1@example.invalid`, `business2@example.invalid` or `business3@example.invalid`. Look for the sign-in email. Alternatively, use the fake phone's Get sign-in link button (a locally seeded one-use link, valid for 15 minutes, following the e2e fixture). If a phone code is requested, refresh the fake phone. Example Plumbing is the business associated with the seeded picks. Use separate browser profiles or private windows for different roles because their session cookies may overlap.
- **Quotes and picks:** open the relevant demo links in the fake phone; sign in as the relevant business first for business pick pages. The seeded connected example is a **free release**, not a paid transaction. The pending Confirm example is intended for testing the fake card flow: the proxy substitutes local fake Stripe.js, no card number is needed. If a payment event appears in the fake phone, click its delivery button to send the signed fake webhook. This flow has not been end-to-end tested.
- **Text replies:** choose a fictional sender and the homeowner, business or masked line. Type a message and press Send fake SMS. The preview obtains the fake provider's signed inbound webhook and sends it to the local app. Refresh the inbox to see replies if generated.

## 4. Stop or reset

Press Ctrl+C in the Docker terminal. To restart, use `docker compose up` from this folder. The database and fake keys persist in named Docker volumes, but the stand-in's in-memory inbox/payment history does not survive a process restart. For a clean demo, run:

```sh
docker compose down -v
```

This deletes **this project's local preview data and fake keys**, not your original repository. Start again with `docker compose up --build`.

## What is fake / safety

All provider credentials are generated locally and are for stand-ins. The running containers use an internal network; the gateway requires a local password on both ports. The preview proxy substitutes the Stripe.js URL and applies additional browser resource restrictions. It does not make every external hyperlink in the original app safe to click: avoid clicking external links and use a disconnected browser/computer after the build if you require absolutely no browser internet traffic. Do not expose or deploy this preview. Do not enter real phone numbers, addresses, emails, card details or production keys. See GAPS.md for features not yet proven.
