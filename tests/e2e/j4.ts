/// <reference types="node" />
// Journey J4's shared steps, the vendor outage (T119; TXT-014, TXT-015, TXT-022, TXT-023, TXT-024,
// WEB-007, WEB-009, FEE-016, FEE-018, FEE-021, FEE-029, INT-003, INT-021, TD-TXT-15, TD-PRIV-02,
// A11Y-021; D-3744, D-3844, D-3889, D-5657, D-5716, D-6333, D-6650), driven by j4_outage.spec.ts
// (mouse) and tests/a11y/j4_keyboard.spec.ts (keyboard) through j3.ts's `Driver`. All on the keyed
// binary; vendor failures are the stand-in's sticky faults (`control.setFaults`, cleared after
// every test) and T964's per-intent Confirm fault, never the app's settings (D-3844). The owner
// signs in only through owner_session.ts and records the suspension and the restore on the owner
// home (the app never infers a suspension, D-3844). Seeds take the app clock. Fake data only.
import { createHash, createHmac, randomBytes, randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { expect, type Browser, type Page } from "@playwright/test";
import type { Control } from "./fixtures";
import { MOUSE, type Driver } from "./j3";
import { STAND_IN, deliverSuccess } from "./j2";
import { blindIndex, keyedIdSecret, keyedUrl, openAsOwner, psql, seal, seedPick, type Seeded } from "./keyed";
import { ownerCode, signInOwner } from "./owner_session";
import { keyedTextIn } from "./twilio_signature";

const BASE = keyedUrl();
/** Any `sk_test_` key: the Stripe stand-in checks only the prefix. */
const STRIPE_AUTH = { authorization: `Bearer sk_test_${"e2e".repeat(4)}` };
/** The brand file the app embeds (D-1932). */
const BRAND = JSON.parse(readFileSync("app/core/data/brand.json", "utf8")) as { display_name: string; short_name: string };
/** INT-004's 911 safety text as the English template holds it, brand tokens filled. */
const SAFETY_TEXT = (JSON.parse(readFileSync("app/messaging/templates/en.json", "utf8")) as { emergency_911: { text: string } })
  .emergency_911.text.replaceAll("{brand_short}", BRAND.short_name).replaceAll("{brand}", BRAND.display_name);
/** The homeowner line the keyed worker sends from (`tests/e2e/webserver.ts`, D-5716). */
const HOMEOWNER_LINE = "+15005550006";
/** Fake 928-555-01xx numbers no other spec uses: the retry homeowners and the AI-outage chat. */
const PHONES = { withEmail: "+19285550196", noEmail: "+19285550197", chat: "+19285550198", gas: "+19285550199" };
/** The call-back alert kinds the owner digest counts as "Call-backs due" (TXT-015, TXT-023). */
const CALL_BACK_KINDS = "('messaging.call_back_due', 'intake.call_back', 'intake.call_back_urgent')";
const [MINUTE, HOUR] = [60, 3600];

/** The newest homeowner mode-state row, as `texting_on|launch_channel|line_state`. */
export const modeState = (): string =>
  psql(`SELECT texting_on || '|' || launch_channel || '|' || line_state FROM messaging.mode_state
    WHERE audience = 'homeowner' ORDER BY seq DESC LIMIT 1`) || "true|sms|working";

/** What `restore` puts back: the homeowner mode state and whether the site banner showed. */
export interface Before { mode: string; banner: boolean }
/** Reads what `restore` puts back (D-5657, D-5285: the values read, never hard-set ones). */
export function before(): Before {
  return { mode: modeState(), banner: bannerShown() };
}

/** Whether the latest `ops.status_banner` row shows the banner (WEB-007; hidden by default). */
function bannerShown(): boolean {
  return psql("SELECT shown FROM ops.status_banner ORDER BY seq DESC LIMIT 1") === "t";
}

/** One homeowner whose quote-link text the worker retries (TXT-014, TXT-015). */
interface Retry { phone: string; email: string; contact: string; outbox: string; body: string }

/** What one J4 run touches, for the steps and the closing checks. */
export interface J4 {
  page: Page;
  control: Control;
  drive: Driver;
  auditFrom: number;
  retries: Retry[];
  queuedFrom: string; // the outbox's newest row ID set after the switch to web-and-email (D-5657)
  callBacks: number; // open call-back alerts before the run
  pick?: Seeded;
}

/** The run's starting marks. */
export function begin(page: Page, control: Control, drive: Driver = MOUSE): J4 {
  page.setDefaultTimeout(30_000);
  return {
    page, control, drive, retries: [], queuedFrom: "",
    auditFrom: Number(psql("SELECT coalesce(max(id), 0) + 1 FROM ops.audit_log")),
    callBacks: Number(psql(`SELECT count(*) FROM ops.alert WHERE kind IN ${CALL_BACK_KINDS} AND resolved_at IS NULL`)),
  };
}

/** Presses the owner page's button `name` and waits for its form's POST to answer and the page to load. */
async function submit(page: Page, drive: Driver, name: string): Promise<void> {
  const answered = page.waitForResponse((r) => r.request().method() === "POST" && r.url().startsWith(`${BASE}/owner/`));
  await drive.press(page.getByRole("button", { name }));
  expect((await answered).status(), `the POST of "${name}"`).toBeLessThan(400);
  await page.waitForLoadState();
}

/** SEC-043: the owner signed in through owner_session.ts, a fresh code, then the owner home. */
async function ownerHome(page: Page, drive: Driver): Promise<void> {
  await signInOwner(page, BASE);
  await page.goto(`${BASE}/owner/step-up`);
  await drive.type(page.getByLabel("Code", { exact: true }), await ownerCode());
  await drive.press(page.getByRole("button", { name: "Check code" }));
  await expect(page.locator("#step-up-done")).toHaveText(/That worked/);
  await page.goto(`${BASE}/owner/home`);
}

/** TXT-021: the launch channel to By text (`web` false) or web-and-email, as stored. */
async function channel(page: Page, drive: Driver, web: boolean): Promise<void> {
  await drive.choose(page.getByLabel(web ? "Web and email only" : "By text"));
  await submit(page, drive, "Save launch channel");
  expect(modeState().split("|")[1]).toBe(web ? "web_and_email" : "sms");
}

/** TXT-021, TXT-024: homeowner texting on or off with the owner's switch, only when it differs. */
async function texting(page: Page, drive: Driver, on: boolean): Promise<void> {
  if (modeState().startsWith(String(!on))) await submit(page, drive, `Turn homeowner texting ${on ? "on" : "off"}`);
  await expect(page.locator("#homeowner-texting")).toContainText(`Texting to homeowners is ${on ? "on" : "off"}.`);
}

/**
 * TD-TXT-15, D-5657, D-6650: puts the homeowner mode and the banner back as `was` read them,
 * through the served owner controls in a fresh context, even when the journey failed midway: a
 * suspended line is restored ("Yes, it works again" leaves it `restored`), a restored one becomes
 * working only by switching texting on (TXT-024), then the read channel and switch are set.
 */
export async function restore(browser: Browser, was: Before): Promise<void> {
  const context = await browser.newContext();
  try {
    const page = await context.newPage();
    page.setDefaultTimeout(30_000);
    await ownerHome(page, MOUSE);
    const [on = "true", launch = "sms", line = "working"] = was.mode.split("|");
    if (modeState().endsWith("|suspended") && line !== "suspended") await submit(page, MOUSE, "Yes, it works again");
    if (modeState().endsWith("|restored") && line === "working") {
      await channel(page, MOUSE, false);
      await texting(page, MOUSE, true);
    }
    await channel(page, MOUSE, launch === "web_and_email");
    await texting(page, MOUSE, on === "true");
    if (line === "suspended" && !modeState().endsWith("|suspended")) await submit(page, MOUSE, "Yes, record the suspension");
    if (!was.banner && bannerShown()) await submit(page, MOUSE, "Hide the status banner");
    expect(before()).toEqual(was);
  } finally {
    await context.close();
  }
}

/** QH-001, QH-008: moves the app clock to 9 a.m. Arizona (UTC-7) unless it is 9 a.m. to 5 p.m. there, so all three retries fall in sending hours. */
async function sendingHours(control: Control): Promise<void> {
  const d = new Date(await control.now());
  const seconds = ((d.getUTCHours() + 17) % 24) * HOUR + d.getUTCMinutes() * MINUTE + d.getUTCSeconds();
  if (seconds < 9 * HOUR || seconds > 17 * HOUR) await control.advanceClock((9 * HOUR - seconds + 24 * HOUR) % (24 * HOUR));
}

/** The vault contact of `phone`, through its blind index. */
function contactOf(phone: string): string {
  return psql(`SELECT contact_id FROM privacy.contact_index WHERE purpose = 'homeowner-phone'
    AND digest = decode('${blindIndex("homeowner-phone", phone).toString("hex")}', 'hex')`);
}

/** A real request by text (consent and the first replies, sent while the carrier works), and her email sealed in the vault when given. */
async function homeowner(phone: string, email: string): Promise<string> {
  expect(await keyedTextIn(phone, "The kitchen faucet leaks", HOMEOWNER_LINE)).toBe(200);
  await expect.poll(() => contactOf(phone), { timeout: 30_000 }).toMatch(/^[0-9a-f-]{36}$/);
  const contact = contactOf(phone);
  await expect.poll(() => psql(`SELECT count(*) FILTER (WHERE status = 'sent') || '/' || count(*) FROM messaging.outbox
    WHERE recipient_id = '${contact}'`), { timeout: 60_000, message: "her first replies sent" }).toMatch(/^([1-9]\d*)\/\1$/);
  if (email !== "") psql(`UPDATE privacy.contact SET email = decode('${seal("privacy.contact", "email", contact, email).toString("hex")}', 'hex') WHERE id = '${contact}'`);
  return contact;
}

/**
 * Setup (labelled, D-6333 M14): her first-quote text queued as `quotes::notify` queues it, the
 * worker's input only. The link is a fake token, never opened: the quote page reached from a real
 * first-quote text is J1's (T222); every retry, fallback and alert below is the real worker's.
 */
function queueFirstQuote(at: string, contact: string): { outbox: string; body: string } {
  const outbox = randomUUID();
  const body = `${BRAND.short_name}: Your first quote for request 9${String(Math.floor(Math.random() * 1000))} is in. See them here: ${BASE}/q/${randomBytes(16).toString("hex")}`;
  psql(`INSERT INTO messaging.outbox (id, idempotency_key, template_id, recipient_id, recipient_kind, subject_ids, body, created_at)
    VALUES ('${outbox}', '${randomBytes(32).toString("hex")}', 'first_quote', '${contact}', 'homeowner', ARRAY['${randomUUID()}'::uuid], '${body}', '${at}')`);
  return { outbox, body };
}

/** The retry row of a text as `failures|outcome`, read from the worker's own record. */
const retryRow = (r: Retry): string =>
  psql(`SELECT failures || '|' || coalesce(outcome, '') FROM messaging.text_retry WHERE outbox_id = '${r.outbox}'`);

/** The first send and the 3 retries, 10, 20 and 30 minutes after the first failure (TXT-014). */
async function failFourTimes(j: J4): Promise<void> {
  for (const r of j.retries) await expect.poll(() => retryRow(r), { timeout: 90_000 }).toBe("1|");
  for (const failures of [2, 3, 4]) {
    await j.control.advanceClock(10 * MINUTE);
    for (const r of j.retries) await expect.poll(() => retryRow(r).split("|")[0], { timeout: 90_000 }).toBe(String(failures));
  }
}

/**
 * J4 step 1 (TXT-014, TXT-015, D-5716): By text in sending hours, the carrier refuses as from a
 * suspended number (21606, not sent, so retried; the `fail` 500 is an unknown outcome, never
 * resent): 3 retries, then the quote link goes by email and is listed for the portal, and with no
 * email on file Casey gets a call-back alert. The other homeowner's email is never hers.
 */
export async function step1Retries(j: J4): Promise<void> {
  await ownerHome(j.page, j.drive);
  await channel(j.page, j.drive, false);
  await texting(j.page, j.drive, true);
  await sendingHours(j.control);
  const email = `j4-retry-${randomBytes(3).toString("hex")}@example.test`;
  const contacts = [await homeowner(PHONES.withEmail, email), await homeowner(PHONES.noEmail, "")];
  await j.control.setFaults({ twilio: "suspended" });
  const at = await j.control.now();
  j.retries = contacts.map((contact, n) => ({ phone: n === 0 ? PHONES.withEmail : PHONES.noEmail, email: n === 0 ? email : "", contact, ...queueFirstQuote(at, contact) }));
  await failFourTimes(j);
  const [withEmail, noEmail] = j.retries;
  if (withEmail === undefined || noEmail === undefined) throw new Error("no retry homeowners");
  await expect.poll(() => retryRow(withEmail), { timeout: 30_000 }).toBe("4|emailed");
  await expect.poll(() => retryRow(noEmail), { timeout: 30_000 }).toBe("4|call_back");
  for (const r of j.retries) expect(psql(`SELECT count(*) FROM messaging.portal_notice WHERE outbox_id = '${r.outbox}' AND recipient_id = '${r.contact}'`), "TXT-014: listed for her portal").toBe("1");
  expect(psql(`SELECT count(*) FROM ops.alert WHERE kind = 'messaging.call_back_due' AND subject_id = '${noEmail.outbox}'`), "TXT-015").toBe("1");
  expect(psql(`SELECT count(*) FROM ops.alert WHERE kind = 'messaging.call_back_due' AND subject_id = '${withEmail.outbox}'`)).toBe("0");
  await expect.poll(async () => (await j.control.sentEmails({ to: email })).filter((e) => e.text.includes(withEmail.body)).length, { timeout: 60_000 }).toBe(1);
  const emails = await j.control.sentEmails();
  expect(emails.filter((e) => e.text.includes(noEmail.body) || e.html.includes(noEmail.body)), "her link in no email").toEqual([]);
  expect((await j.control.sentTexts()).filter((m) => m.body === withEmail.body || m.body === noEmail.body), "nothing reached the carrier").toEqual([]);
}

/** One web chat message on a fresh request page; returns once the page shows it. */
async function chat(j: J4, words: string): Promise<void> {
  await j.page.context().clearCookies();
  await j.page.goto(`${BASE}/request`);
  await j.drive.type(j.page.getByLabel("What job do you need done?"), words);
  await j.drive.press(j.page.getByRole("button", { name: "Send", exact: true }));
}

/** INT-003, INT-004, TXT-024: a 911-list web chat message gets the safety text on the page at once, and a new critical alert. */
async function safety(j: J4, words: string): Promise<void> {
  const [start, critical] = [Date.parse(await j.control.now()), Number(psql("SELECT count(*) FROM ops.alert WHERE severity = 'critical'"))];
  await chat(j, words);
  await expect(j.page.locator("main ol")).toContainText(SAFETY_TEXT);
  expect(Date.parse(await j.control.now()) - start, "INT-003: within 5 minutes").toBeLessThanOrEqual(5 * MINUTE * 1000);
  await expect.poll(() => Number(psql("SELECT count(*) FROM ops.alert WHERE severity = 'critical'")), { timeout: 30_000 }).toBeGreaterThan(critical);
}

/** WEB-009: a new request through the web chat still works: number, code, the request taken on the page. */
async function webRequest(j: J4, phone: string, words: string): Promise<void> {
  await chat(j, words);
  await j.drive.type(j.page.getByLabel("Your mobile number"), phone);
  await j.drive.press(j.page.getByRole("button", { name: "Text me a code" }));
  const reply = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(phone)}`);
  await j.drive.type(j.page.getByLabel("The code we texted you"), ((await reply.json()) as { code: string }).code);
  await j.drive.press(j.page.getByRole("button", { name: "Check the code" }));
  await expect(j.page.locator("#chat-notice")).toContainText("we've got your request");
}

/**
 * J4 step 2 (TXT-022, TXT-023, TXT-024, WEB-007, WEB-009, A11Y-018): the owner records the
 * suspension; texting pauses and no other number is used; a "smell gas" web chat message gets the
 * safety text and a critical alert and turns the banner on (`role="status"`); a new web chat
 * request works; the digest's call list holds the call-backs. Then web-and-email (D-5657).
 */
export async function step2Suspension(j: J4): Promise<void> {
  const textsFrom = (await j.control.sentTexts()).length;
  await ownerHome(j.page, j.drive);
  await submit(j.page, j.drive, "Yes, record the suspension");
  expect(modeState()).toMatch(/\|suspended$/);
  await safety(j, "I smell gas in the kitchen near the stove.");
  await j.page.goto(`${BASE}/`);
  await expect(j.page.getByRole("status").and(j.page.locator(".site-banner"))).toBeVisible();
  await webRequest(j, PHONES.gas, "The kitchen faucet drips all night.");
  await ownerHome(j.page, j.drive);
  await j.page.goto(`${BASE}/owner/digest`);
  const open = Number(psql(`SELECT count(*) FROM ops.alert WHERE kind IN ${CALL_BACK_KINDS} AND resolved_at IS NULL`));
  expect(open, "TXT-023: the call list holds the run's call-backs").toBeGreaterThan(j.callBacks);
  await expect(j.page.locator("#digest-lines")).toContainText(`Call-backs due: ${String(open)}`);
  expect((await j.control.sentTexts()).slice(textsFrom), "TXT-022: no text from any number while suspended").toEqual([]);
  await j.page.goto(`${BASE}/owner/home`);
  await channel(j.page, j.drive, true);
  await expect(j.page.locator("#homeowner-texting")).toContainText("Texting to homeowners is off.");
  j.queuedFrom = psql("SELECT coalesce(max(created_at), 'epoch')::text FROM messaging.outbox");
}

/** HMAC of the derived idempotency key (`adapters::IdempotencyKey::derive`) of pick attempt `n`. */
function attemptKey(pick: string, n: number): string {
  const mac = createHmac("sha256", keyedIdSecret());
  for (const part of ["payments.charge_attempt", `pick-${pick}-try${String(n)}`]) {
    const len = Buffer.alloc(8);
    len.writeBigUInt64BE(BigInt(Buffer.byteLength(part)));
    mac.update(len).update(part);
  }
  return mac.digest("hex");
}

/** The stand-in's recorded Confirm calls on `intent`: each key's SHA-256 and the outcome (D-6341). */
async function confirmAttempts(page: Page, intent: string): Promise<{ idempotency_key_digest: string; outcome: string }[]> {
  const reply = await page.request.get(`${STAND_IN}/_stand_in/stripe/confirm_attempts?payment_intent=${intent}`);
  return ((await reply.json()) as { attempts: { idempotency_key_digest: string; outcome: string }[] }).attempts;
}

/** One Confirm press on its own business page with `card`; the attempt row's status once recorded. */
async function press(j: J4, seeded: Seeded, card: string, n: number): Promise<string> {
  const browser = j.page.context().browser();
  if (browser === null) throw new Error("no browser");
  const context = await browser.newContext();
  try {
    const page = await context.newPage();
    await openAsOwner(page, seeded, card);
    await j.drive.press(page.getByRole("button", { name: `Confirm and pay $${String(seeded.feeCents / 100)}` }));
    await expect.poll(() => psql(`SELECT status FROM payments.charge_attempt WHERE pick_id = '${seeded.pick}' AND try_no = ${String(n)}`), { timeout: 30_000 }).not.toBe("");
    return psql(`SELECT status FROM payments.charge_attempt WHERE pick_id = '${seeded.pick}' AND try_no = ${String(n)}`);
  } finally {
    await context.close();
  }
}

const sha256 = (s: string): string => createHash("sha256").update(s).digest("hex");
/** The pick's stripe-down timer as `seconds from attempt 2's start to due|ended`. */
const stripeDown = (pick: string): string =>
  psql(`SELECT extract(epoch FROM t.due_at - a.started_at)::bigint || '|' || (t.ended_at IS NOT NULL) FROM payments.pay_timer t
    JOIN payments.charge_attempt a ON a.pick_id = t.pick_id AND a.try_no = 2 WHERE t.pick_id = '${pick}' AND t.kind = 'stripe-down'`);
const intentEnded = (pick: string): string => psql(`SELECT ended_at IS NOT NULL FROM payments.pick_intent WHERE pick_id = '${pick}'`);

/**
 * FEE-016, FEE-018: the pick's PaymentIntent is made by a first press (setup: a declined test card);
 * T964's per-intent fault then makes the second press's Confirm unreachable, and the global fault
 * keeps every later check from Stripe. Each attempt went with its own derived key; the release is
 * due exactly 4 hours after the unreachable attempt.
 */
async function unreachableConfirm(j: J4, seeded: Seeded): Promise<string> {
  expect(await press(j, seeded, "pm_card_chargeDeclined", 1), "setup: the first press opens the intent").toBe("declined");
  const intent = psql(`SELECT stripe_intent_id FROM payments.pick_intent WHERE pick_id = '${seeded.pick}'`);
  const armed = await j.page.request.post(`${STAND_IN}/_stand_in/stripe/confirm_fault`, { data: { payment_intent: intent, fault: "unavailable" } });
  expect(armed.status()).toBe(200);
  expect(await press(j, seeded, "pm_card_visa", 2), "a 503 is never a decline").toMatch(/^(sent|unreachable)$/);
  await j.control.setFaults({ stripe: "unavailable" });
  const attempts = await confirmAttempts(j.page, intent);
  expect(attempts.map((a) => a.idempotency_key_digest), "FEE-016: one key per attempt").toEqual([1, 2].map((n) => sha256(attemptKey(seeded.pick, n))));
  expect(attempts[1]?.outcome).toBe("unavailable");
  expect(stripeDown(seeded.pick), "FEE-018: the release is due 4 hours on").toBe(`${String(4 * HOUR)}|false`);
  return intent;
}

/** FEE-018: not ended 30 seconds early; at the due time the pick ends with no release and the job moves on. */
async function fourHourRelease(j: J4, seeded: Seeded): Promise<void> {
  const due = Number(psql(`SELECT extract(epoch FROM due_at)::bigint FROM payments.pay_timer WHERE pick_id = '${seeded.pick}' AND kind = 'stripe-down'`));
  await j.control.advanceClock(due - Math.floor(Date.parse(await j.control.now()) / 1000) - 30);
  await j.page.waitForTimeout(5_000);
  expect(intentEnded(seeded.pick), "not ended before its due time").toBe("f");
  await j.control.advanceClock(60);
  await expect.poll(() => intentEnded(seeded.pick), { timeout: 90_000 }).toBe("t");
  await expect.poll(() => psql(`SELECT status FROM jobs.job WHERE id = '${seeded.job}'`), { timeout: 30_000 }).not.toMatch(/^(awaiting_confirm|payment_pending)$/);
  expect(psql(`SELECT count(*) FROM picks.release WHERE pick_id = '${seeded.pick}'`)).toBe("0");
}

/** The stand-in's succeeded charges for `pick`: amount and amount refunded, in cents. */
async function chargeOf(page: Page, pick: string): Promise<{ amount: number; refunded: number }[]> {
  const reply = await page.request.get(`${STAND_IN}/stripe/v1/charges?created[gte]=0&limit=100`, { headers: STRIPE_AUTH });
  const listed = (await reply.json()) as { data: { metadata?: { pick_id?: string }; status: string; amount: number; amount_refunded?: number }[] };
  return listed.data.filter((c) => c.metadata?.pick_id === pick && c.status === "succeeded").map((c) => ({ amount: c.amount, refunded: c.amount_refunded ?? 0 }));
}

/**
 * J4 step 3 (FEE-016, FEE-018, FEE-021): Stripe unreachable at Confirm; after 4 hours the pick is
 * released; Stripe comes back and the same attempt's late success arrives, its webhook twice:
 * refunded once with one ledger refund, Casey told once, nothing released.
 */
export async function step3Stripe(j: J4): Promise<void> {
  const seeded = seedPick({ at: await j.control.now() });
  j.pick = seeded;
  const intent = await unreachableConfirm(j, seeded);
  await fourHourRelease(j, seeded);
  await j.control.setFaults({ stripe: null });
  expect((await j.page.request.delete(`${STAND_IN}/_stand_in/stripe/confirm_fault?payment_intent=${intent}`)).status()).toBe(200);
  const late = await j.page.request.post(`${STAND_IN}/stripe/v1/payment_intents/${intent}/confirm`, {
    headers: { ...STRIPE_AUTH, "idempotency-key": attemptKey(seeded.pick, 2) }, form: { payment_method: "pm_card_visa" },
  });
  expect(late.status(), "the second attempt's own Confirm succeeds late").toBe(200);
  expect(await deliverSuccess(j.page.request, seeded.pick)).toBe(200);
  expect(await deliverSuccess(j.page.request, seeded.pick), "the same success again").toBe(200);
  await expect.poll(() => psql(`SELECT string_agg(kind || ':' || abs(amount_cents), ',' ORDER BY seq) FROM payments.ledger_entry
    WHERE job_id = '${seeded.job}' AND kind IN ('charge', 'refund')`), { timeout: 60_000 }).toBe(`charge:${String(seeded.feeCents)},refund:${String(seeded.feeCents)}`);
  expect(await chargeOf(j.page, seeded.pick)).toEqual([{ amount: seeded.feeCents, refunded: seeded.feeCents }]);
  expect(psql(`SELECT count(*) FROM ops.alert WHERE kind = 'payments.late_success' AND subject_id = '${seeded.pick}'`), "FEE-021: Casey told once").toBe("1");
  expect(psql(`SELECT count(*) FROM picks.release WHERE pick_id = '${seeded.pick}'`), "no late release").toBe("0");
}

/**
 * J4 step 4 (INT-021, INT-003, D-492, D-3844): the stand-in AI answers 529. No process builds an
 * AI client before T299, so this checks the AI-off path: the request goes on at once to its next
 * fixed question, no "we have your message" text; "sparks" gets the safety text within 5 minutes.
 */
export async function step4Ai(j: J4): Promise<void> {
  await j.control.setFaults({ ai: "529" });
  await webRequest(j, PHONES.chat, "AC blowing warm air");
  await expect(j.page.locator("main form").locator("textarea, input:not([type=hidden])")).toHaveCount(1);
  await expect(j.page.locator("main")).not.toContainText(/we have your message/i);
  await safety(j, "There are sparks coming from the electrical outlet.");
  await j.control.setFaults({ ai: null });
}

/** D-5657: no homeowner text row queued after the switch to web-and-email (pre-switch rows may still go). */
function noNewText(j: J4): void {
  expect(j.queuedFrom).not.toBe("");
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_kind = 'homeowner' AND created_at > '${j.queuedFrom}'`), "TD-TXT-15").toBe("0");
}

/** The reconcile's alerts that mean something did not match (FEE-029). */
const unmatched = (): string =>
  psql("SELECT count(*) FROM ops.alert WHERE kind IN ('payments.ledger_mismatch', 'payments.unknown_charge', 'payments.reconcile_charge_failed')");
const checkpoint = (): string => psql("SELECT coalesce(max(run_started_at)::text, '') FROM payments.reconcile_checkpoint");

/**
 * J4 step 5 (TXT-024, FEE-029): the vendors recover; the owner records the restore (the line is
 * `restored`; texting stays off in web-and-email until `restore` switches it on, D-6650); the
 * nightly reconcile runs and finds nothing unmatched.
 */
export async function step5Recover(j: J4): Promise<void> {
  await j.control.clearFaults();
  await ownerHome(j.page, j.drive);
  await submit(j.page, j.drive, "Yes, it works again");
  expect(modeState()).toBe("false|web_and_email|restored");
  const [ran, alerts] = [checkpoint(), unmatched()];
  await j.control.advanceClock(25 * HOUR);
  await expect.poll(checkpoint, { timeout: 120_000 }).not.toBe(ran);
  expect(unmatched(), "FEE-029: nothing unmatched").toBe(alerts);
  expect(psql(`SELECT count(*) FROM payments.reconcile_open WHERE pick_id = '${j.pick?.pick ?? randomUUID()}'`)).toBe("0");
  noNewText(j);
}

/** TD-PRIV-02: the run's sentinel phones and email appear nowhere outside the vault: the database without `privacy`, the page, other emails. */
async function sentinels(j: J4): Promise<void> {
  const dump = spawnSync("pg_dump", ["--data-only", "--exclude-schema=privacy", process.env.DATABASE_URL ?? ""], { encoding: "utf8", maxBuffer: 512 * 1024 * 1024 });
  expect(dump.status, "pg_dump").toBe(0);
  const emails = (await j.control.sentEmails()).filter((e) => !j.retries.some((r) => r.email !== "" && e.to.includes(r.email)));
  const shown = [dump.stdout, await j.page.content(), ...emails.map((e) => e.text + e.html)].join("\n");
  for (const r of j.retries) {
    for (const sentinel of [r.phone, r.phone.slice(2), r.email].filter((s) => s !== "")) expect(shown.includes(sentinel), "TD-PRIV-02").toBe(false);
  }
}

/**
 * The closing checks (docs/test-design.md section 5, TD-PRIV-02, TD-TXT-15): no text queued after
 * the switch and none sent twice; one charge for the pick, the ledger equal to the stand-in to the
 * cent; an audit row for each mode change and the pick's attempts; no sentinel outside the vault.
 */
export async function closingChecks(j: J4): Promise<void> {
  noNewText(j);
  expect(psql("SELECT count(*) FROM (SELECT provider_sid FROM messaging.outbox WHERE provider_sid IS NOT NULL GROUP BY provider_sid HAVING count(*) > 1) d")).toBe("0");
  const pick = j.pick;
  if (pick === undefined) throw new Error("no outage pick");
  const charges = await chargeOf(j.page, pick.pick);
  expect(charges.length, "no duplicate charge").toBe(1);
  const ledger = psql(`SELECT coalesce(sum(CASE kind WHEN 'charge' THEN amount_cents WHEN 'refund' THEN -abs(amount_cents) ELSE 0 END), 0)
    FROM payments.ledger_entry WHERE job_id = '${pick.job}'`);
  expect(Number(ledger)).toBe(charges.reduce((sum, c) => sum + c.amount - c.refunded, 0));
  const from = String(j.auditFrom);
  expect(Number(psql(`SELECT count(*) FROM ops.audit_log WHERE id >= ${from} AND action = 'messaging.mode_changed'`)), "suspension, channel, restore").toBeGreaterThanOrEqual(3);
  expect(psql(`SELECT count(*) FROM ops.audit_log WHERE id >= ${from} AND subject_id = '${pick.pick}'`)).not.toBe("0");
  await sentinels(j);
}

