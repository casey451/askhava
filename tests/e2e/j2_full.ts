/// <reference types="node" />
// T851 J2, TD-BIZ-22/25, TD-PRIV-02; D-5836, D-5979, D-6165. Fake data only.
import { createDecipheriv, createHash, randomBytes } from "node:crypto";
import { spawnSync } from "node:child_process";
import { expect, type Page } from "@playwright/test";
import type { Control, SentEmail } from "./fixtures";
import { MOUSE, type Driver } from "./j3";
import { keyedUrl, psql, serve, stripeCalls, stripeDelivery, WAITING } from "./keyed";
import { callsTo, closing, STAND_IN, standInCode, storeRocList, boundBusiness, RECORD_PHONE, plumbingOnBeforeLaunch } from "./j2";
import { allProviderRows, captureLog, logBoundary, proveJourney, type Audit, type Capture, type Expected, type Money, type Notice, type Sentinel, type Stage } from "./journey_proof";
import { keyedSecrets } from "./webserver";
import { fixtureAt, type JourneyOptions } from "./sentinel_helpers";
import { cardNotice, Inventory, textsAbout, type Declared } from "./sentinel_inventory";
import { TWILIO_SMS_PATH, twilioSignature } from "./twilio_signature";

const BASE = keyedUrl();
const ACCOUNT = `AC${"0".repeat(32)}`;
const TO = "+15005550006";
const IP = "192.0.2.181";
const BUSINESS = "Example Plumbing Co";
const QUOTE_LINK = /\/b\/a\/quote\/[0-9a-f-]+\/[0-9a-f]+/;
const CONFIRM_LINK = /\/b\/a\/confirm\/[0-9a-f-]+\/[0-9a-f]+/;
const LOGS = ["keyed-web", "worker"] as const;
interface ProofState {
  texts: Set<string>; emails: Set<string>; calls: string[];
  logs: ReturnType<typeof logBoundary>[]; captures: Capture[];
}
const proof = new WeakMap<Journey, ProofState>();
const quoteOrder = new WeakMap<Journey, Candidate[]>();
function state(j: Journey): ProofState {
  const found = proof.get(j);
  if (!found) throw new Error("missing pre-signup proof baseline");
  return found;
}
/** Pre-signup provider and log baseline (D-6799, D-6826). */
export async function baseline(j: Journey): Promise<void> {
  proof.set(j, { texts: new Set((await j.control.sentTexts()).map((t) => t.sid)),
    emails: new Set((await j.control.sentEmails()).map((m) => m.id)),
    calls: await callsTo(j.page.request, Array.from({ length: 100 }, (_, i) => `+192855501${String(i).padStart(2, "0")}`)),
    logs: LOGS.map(logBoundary), captures: [] });
}
async function noBusinessContact(j: Journey): Promise<void> {
  const before = state(j);
  const phones = [...new Set([RECORD_PHONE, ...j.businesses.map((b) => b.phone)])];
  const sent = (await j.control.sentTexts()).filter((t) => !before.texts.has(t.sid) && phones.includes(t.to));
  // j1_homeowner.spec.ts's homeowner shares the record phone (D-6486): its late homeowner texts are not texts to a business.
  const listed = sent.map((t) => `'${t.sid}'`).join(",");
  const homeowner = listed ? psql(`SELECT provider_sid FROM messaging.outbox WHERE recipient_kind='homeowner' AND provider_sid IN (${listed})`).split("\n") : [];
  expect(sent.map((t) => t.sid).filter((sid) => !homeowner.includes(sid))).toEqual([]);
  expect(await callsTo(j.page.request, phones)).toEqual(before.calls.filter((call) => phones.some((phone) => call.startsWith(`${phone} `))));
}
export interface Candidate { id: string; email: string; phone: string }
export interface Journey {
  page: Page; control: Control; from: string; name: string; address: string;
  conversation: string; contact: string; job: string; path: string; pick: string;
  businesses: Candidate[]; selected: Candidate | undefined; fee: number; seen: Set<string>;
}
interface Message { id: string; template: string; body: string | null; key: string; status: string }
/** New journey state, without manufacturing any lifecycle rows. */
export function journey(page: Page, control: Control, from: string, name: string, address: string): Journey {
  return { page, control, from, name, address, conversation: "", contact: "", job: "", path: "", pick: "", businesses: [], selected: undefined, fee: 0, seen: new Set() };
}
/** Signed Twilio form delivery, optionally using a pre-signed stand-in response unchanged. */
export async function postForm(path: string, form: Record<string, string>, signature = twilioSignature(path, form)): Promise<Response> {
  return fetch(BASE + path, { method: "POST", headers: { "content-type": "application/x-www-form-urlencoded", "x-twilio-signature": signature }, body: new URLSearchParams(form) });
}
/** Sends a fake homeowner text with a unique inbound SID, returning that SID. */
export async function text(j: Journey, body: string, sid = `SM${randomBytes(16).toString("hex")}`): Promise<string> {
  const reply = await postForm(TWILIO_SMS_PATH, { AccountSid: ACCOUNT, Body: body, From: j.from, MessageSid: sid, NumMedia: "0", To: TO });
  expect(reply.status).toBe(200);
  return sid;
}
/** Outbox bodies survive sender scrubbing via the exact provider message key (T861). */
export async function messages(j: Journey): Promise<Message[]> {
  const records = JSON.parse(psql(`SELECT coalesce(json_agg(json_build_object('id',id,'template',template_id,'body',body,'key',idempotency_key,'status',status) ORDER BY created_at), '[]') FROM messaging.outbox WHERE recipient_id='${j.contact}'`)) as Message[];
  return Promise.all(records.map(async (m) => {
    if (m.body !== null) return m;
    const sent = await j.control.sentTexts({ key: m.key });
    expect(sent.length, `exact carrier MessageKey for ${m.template}:${m.status}`).toBe(1);
    return { ...m, body: sent[0]?.body ?? "" };
  }));
}
/** Her texts: the harness sets no homeowner number, so these are the queued outbox rows (D-2764). */
async function homeownerTexts(j: Journey): Promise<string[]> {
  return (await messages(j)).map((m) => m.body ?? "");
}
/** Checks exactly the fresh queued templates for a synchronous intake reply. */
export async function say(j: Journey, body: string, expected: string[]): Promise<Message[]> {
  await text(j, body);
  const fresh = (await messages(j)).filter((m) => !j.seen.has(m.id));
  fresh.forEach((m) => j.seen.add(m.id));
  expect(fresh.map((m) => m.template).sort()).toEqual([...expected].sort());
  return fresh;
}
/** Move only forward to a daytime send window, before any new journey starts. */
export async function daytime(control: Control): Promise<void> {
  const date = new Date(await control.now());
  const minute = ((date.getUTCHours() + 17) % 24) * 60 + date.getUTCMinutes();
  if (minute < 480 || minute >= 1200) await control.advanceClock(((510 - minute + 1440) % 1440) * 60);
}
/** Forward to the next 8:30 a.m. Arizona, so a new card is still open at that day's 5 p.m. slot (CARD-022). */
async function nextMorning(control: Control): Promise<void> {
  const date = new Date(await control.now());
  const minute = ((date.getUTCHours() + 17) % 24) * 60 + date.getUTCMinutes();
  await control.advanceClock((((510 - minute + 1440) % 1440) || 1440) * 60);
}
/** CARD-022: a card sent from 4 p.m. Arizona has under MIN_LEFT (1 hour) at the next 5 p.m. slot, so send it between 8 a.m. and 4 p.m. */
async function cardDay(control: Control): Promise<void> {
  const date = new Date(await control.now());
  const minute = ((date.getUTCHours() + 17) % 24) * 60 + date.getUTCMinutes();
  if (minute < 480 || minute >= 960) await nextMorning(control);
}
/** Polls a specific queued template, with a positive existence assertion. */
export async function notice(j: Journey, template: string): Promise<Message> {
  await expect.poll(async () => (await messages(j)).filter((m) => m.template === template).length, { timeout: 30_000 }).toBeGreaterThan(0);
  const result = (await messages(j)).filter((m) => m.template === template).at(-1);
  if (!result) throw new Error("expected notice absent");
  j.seen.add(result.id);
  return result;
}
/** Extracts a served path from delivered content; never follows a vendor origin. */
export function pathFrom(body: string, pattern: RegExp): string {
  const path = pattern.exec(body)?.[0];
  if (!path) throw new Error("expected served link missing from delivered notice; inspect producer before changing test");
  return path.replaceAll("&amp;", "&");
}
/** Resolve the actual conversation by the first signed inbound SID. */
export async function start(j: Journey, body: string): Promise<void> {
  await daytime(j.control);
  const sid = await text(j, body);
  await text(j, body, sid);
  const row = psql(`SELECT c.id || '|' || h.contact_id FROM intake.conversation c JOIN intake.homeowner h ON h.id=c.homeowner_id JOIN messaging.inbox i ON i.id=c.first_inbox_id WHERE i.message_sid='${sid}'`);
  const [conversation = "", contact = ""] = row.split("|");
  expect(conversation).toMatch(/^[0-9a-f-]{36}$/);
  expect(contact).toMatch(/^[0-9a-f-]{36}$/);
  j.conversation = conversation; j.contact = contact;
  const got = await messages(j);
  expect(got.map((m) => m.template).sort()).toEqual(["consent", "zip_question"]);
  expect(got.find((m) => m.template === "consent")?.body).not.toMatch(/Reply (OK|YES)/i);
  expect(psql(`SELECT channel FROM intake.consent_record WHERE conversation_id='${j.conversation}'`)).toBe("sms");
  expect(psql(`SELECT count(*) FROM intake.emergency_event WHERE conversation_id='${j.conversation}'`)).toBe("0");
  got.forEach((m) => j.seen.add(m.id));

}
/** Reads the request's actual job, after ZIP/area selection. */
export function jobOf(j: Journey): string {
  const id = psql(`SELECT job_id FROM intake.conversation WHERE id='${j.conversation}'`);
  expect(id).toMatch(/^[0-9a-f-]{36}$/);
  return id;
}
/** Find a delivered email, not a manufactured action token. The drain runs once a minute (`email_due::DUE_EVERY`), so a row queued just after a run waits for the next. */
export async function mail(j: Journey, email: string, matches: (m: SentEmail) => boolean): Promise<SentEmail> {
  await expect.poll(async () => (await j.control.sentEmails({ to: email })).filter(matches).length, { timeout: 180_000 }).toBeGreaterThan(0);
  const result = (await j.control.sentEmails({ to: email })).filter(matches).at(-1);
  if (!result) throw new Error("expected email absent");
  return result;
}
/** Real quote form fields; the caller chooses the diagnostic or firm format. */
export async function fillQuote(j: Journey, diagnostic: boolean, note: string, drive: Driver = MOUSE): Promise<void> {
  const p = j.page;
  await drive.type(p.getByLabel(diagnostic ? "Visit fee ($)" : "Price ($)", { exact: true }), diagnostic ? "89" : "650.00");
  await drive.type(p.getByLabel(/^Note for the homeowner/), note);
  for (const [name = "", value = ""] of [["trip_fee", "none"], ["parts", diagnostic ? "on_site" : "included"], ["permit", "not_needed"], ["may_change", "no"], ["visit_part", "morning"], ["spanish", "no"]]) {
    await drive.choose(p.locator(`input[name="${name}"][value="${value}"]`));
  }
  await drive.type(p.getByLabel("Date", { exact: true }), new Date(Date.parse(await j.control.now()) + 86_400_000).toISOString().slice(0, 10));
  await drive.press(p.getByRole("button", { name: /^(?:Review fee|Send quote) for job \d+$/ }));
  if (await p.locator("#fee-review").isVisible()) {
    await expect(p.locator("#fee-lines")).toContainText("fee is $75 (price $");
    await drive.press(p.getByRole("button", { name: /^Send quote for job \d+$/ }));
  }
}
/** Required share, Go back, bad and good Verify code, one real pick. */
export async function pickQuote(j: Journey, n: number, drive: Driver = MOUSE): Promise<void> {
  const p = j.page;
  await p.context().clearCookies();
  await p.goto(BASE + j.path);
  const button = p.getByRole("button", { name: `Pick #${String(n)}` });
  await drive.press(button);
  await expect(p.locator("#share")).not.toBeChecked();
  await drive.press(p.locator("#final-pick"));
  expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
  await expect(p.locator("#final-pick + #terms-line")).toHaveText(/^By picking, you agree to the Terms/);
  await drive.press(p.getByRole("link", { name: "Go back" }));
  await drive.press(button);
  await drive.choose(p.locator("#share"));
  await drive.press(p.locator("#final-pick"));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText(/^Finish your pick for request \d+$/);
  await expect(p.getByText(/who lets|call window/i)).toHaveCount(0);
  await drive.press(p.getByRole("button", { name: "Call me with the code instead" }));
  await expect(p.getByText("We called your phone with a 6-digit code")).toBeVisible();
  await drive.choose(p.getByLabel(/^A phone call/));
  const code = await verifyPhone(j, j.from);
  await drive.type(p.getByLabel("6-digit code"), code === "000000" ? "111111" : "000000");
  await drive.press(p.getByRole("button", { name: "Finish my pick" }));
  await expect(p.locator("#code-error")).toBeVisible();
  expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
  await drive.choose(p.getByLabel(/^A phone call/));
  await drive.type(p.getByLabel("6-digit code"), code);
  await drive.press(p.getByRole("button", { name: "Finish my pick" }));
  await expect(p.locator("#pick-result")).toBeFocused();
  await expect(p.locator("#pick-result")).toContainText(/Done\./);
  expect(psql(`SELECT channel FROM intake.terms_acceptance WHERE conversation_id='${j.conversation}'`)).toBe("quote_page");
  j.pick = psql(`SELECT id FROM picks.pick WHERE job_id='${j.job}'`);
  expect(j.pick).toMatch(/^[0-9a-f-]{36}$/);
  j.selected = (quoteOrder.get(j) ?? j.businesses)[n - 1];
  if (!j.selected) throw new Error("missing expected selected candidate");
  expect(psql(`SELECT business_id FROM picks.pick WHERE id='${j.pick}'`)).toBe(j.selected.id);
}
/** Use the delivered original notice for this job and selected recipient. */
function jobNumber(j: Journey): string {
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  expect(number).toMatch(/^\d+$/);
  return number;
}
async function pickMail(j: Journey): Promise<SentEmail> {
  const b = selected(j);
  const number = jobNumber(j);
  return mail(j, b.email, (e) => new RegExp(`picked your quote for job ${number}\\b`, "i").test(e.subject) && /Accept by/i.test(e.subject));
}
function selected(j: Journey): Candidate {
  if (!j.selected) throw new Error("missing chosen business");
  return j.selected;
}
async function verifyPhone(j: Journey, phone: string): Promise<string> {
  const reply = await j.page.request.get(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(phone)}`);
  expect(reply.status()).toBe(200);
  const code = (await reply.json() as { code: string }).code;
  expect(code).toBe(standInCode(phone));
  return code;
}
/** Read the actual recipient-bound link; never insert or mint a token. */
async function confirmReview(j: Journey, drive: Driver): Promise<void> {
  const b = selected(j), p = j.page;
  const m = await pickMail(j);
  const link = pathFrom(m.text + " " + m.html, CONFIRM_LINK);
  expect(link.split("/")[4]).toBe(j.pick);
  const hash = createHash("sha256").update(`action:confirm:${j.pick}:${link.split("/")[5] ?? ""}`).digest("hex");
  const unused = (): string => psql(`SELECT used_at IS NULL FROM portals.login_link l JOIN businesses.team_member m ON m.id=l.member_id WHERE l.token_sha256=decode('${hash}','hex') AND l.business_id='${b.id}' AND m.business_id='${b.id}' AND m.is_owner`);
  expect(unused()).toBe("t");
  await p.context().clearCookies();
  await serve(p, "pm_card_us");
  await p.goto(BASE + link);
  await drive.press(p.getByRole("button", { name: /^Confirm/ }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("Type your code to see the job");
  await expect(p.locator("#code-sent")).toHaveText("We emailed a code to your sign-in address. Type it below.");
  expect(unused()).toBe("t");
  // TD-BIZ-25: with business texting off the member has no phone that gets texts, so the code is emailed.
  const code = await verifyPhone(j, b.email);
  await drive.type(p.getByLabel("6-digit code"), code === "000000" ? "000001" : "000000");
  await drive.press(p.getByRole("button", { name: "Continue" }));
  await expect(p.locator("#code-error")).toHaveText(/^Error: /);
  expect(unused()).toBe("t");
  await drive.type(p.getByLabel("6-digit code"), code);
  await drive.press(p.getByRole("button", { name: "Continue" }));
  await expect(p.getByRole("heading", { level: 2, name: "Before you confirm" })).toBeVisible();
  expect(unused()).toBe("f");
}
/** Paid confirm from actual notice, no authorization fixture. */
export async function pay(j: Journey, drive: Driver = MOUSE, picked: Activity = PICKED): Promise<void> {
  const b = selected(j), p = j.page;
  await confirmReview(j, drive);
  j.fee = 7500;
  expect(psql(`SELECT amount_cents FROM payments.pick_fee WHERE pick_id='${j.pick}'`)).toBe("7500");
  await expect(p.locator("#fee-line")).toHaveText(/^Introduction fee by job size: \$75\. /);
  await expect(p.getByRole("link", { name: "Go back" })).toBeVisible();
  await expect.poll(() => stripeCalls(p)).toEqual(["init test key", "mount #card-element"]);
  const authorization = (await p.locator("#save-card-text").textContent() ?? "").replace(/^Next time it's one tap\. /, "");
  expect(authorization.length).toBeGreaterThan(0);
  expect(psql(`SELECT count(*) FROM payments.card_authorization WHERE business_id='${b.id}'`)).toBe("0");
  await captureStage(j, "preRelease", picked);
  await sentinelPreRelease(j, p);
  await drive.choose(p.locator("#save-card"));
  await drive.press(p.getByRole("button", { name: "Confirm and pay $75" }));
  await expect(p.locator("#confirm-status")).toHaveText(WAITING);
  expect(closing(b.id, j.pick, j.job).releases).toBe(0);
  // The press records the acceptance (T567) and the saved card rests on its own row with the same text.
  const saved = psql(`SELECT DISTINCT text FROM payments.card_authorization WHERE business_id='${b.id}' AND version=(SELECT terms_version FROM payments.pick_fee WHERE pick_id='${j.pick}') AND accepted_at IS NOT NULL`);
  expect(saved).toBe(authorization);
  await replayPayment(j);
  await expect.poll(() => closing(b.id, j.pick, j.job).releases, { timeout: 30_000 }).toBe(1);
  expect(closing(b.id, j.pick, j.job).basis).toBe("paid");
  await p.goto(`${BASE}/b/picks/${j.pick}`);
  await expect(p.locator("main")).toContainText(j.name.split(" ")[0] ?? "");
  await expect(p.locator("main")).toContainText(j.address);
  const shown = await p.locator("main").innerText();
  expect(shown.replace(/\D/g, "").includes(j.from.slice(2))).toBe(false);
  expect(shown.includes(j.name.split(" ").slice(1).join(" "))).toBe(false);
  const run = sentinels.get(j);
  run?.inventory.page("released-view", "business", b.id, j.job, shown, run.fixture);
}
/** Identical Stripe event bytes and signature replay (SEC-017). */
async function replayPayment(j: Journey): Promise<void> {
  const r = await j.page.request.get(`${STAND_IN}/stripe/v1/events?type=payment_intent.succeeded`, { headers: { authorization: `Bearer sk_test_${"e2e".repeat(4)}` } });
  expect(r.status()).toBe(200);
  const events = (await r.json() as { data: { data: { object: { metadata?: { pick_id?: string } } } }[] }).data;
  const event = events.find((e) => e.data.object.metadata?.pick_id === j.pick);
  expect(event !== undefined).toBe(true);
  const payload = JSON.stringify(event);
  const headers = stripeDelivery(payload, Math.floor(Date.now() / 1000));
  // Outside the page context: its sign-up client address header is not the stand-in's (SEC-049).
  for (let i = 0; i < 2; i += 1) expect((await fetch(BASE + "/webhooks/stripe", { method: "POST", headers, body: payload })).status).toBe(200);
}
const GOOGLE = "https://g.page/laftly-fixture-open";
const YELP = "https://www.yelp.com/biz/laftly-fixture-open";
/** CON-019, LIC-006/027: real signup form and R-37 fixture, no preaccepted E-SIGN. */
export async function signup(j: Journey, drive: Driver = MOUSE): Promise<void> {
  await baseline(j);
  await j.page.context().setExtraHTTPHeaders({ "x-real-ip": IP });
  await daytime(j.control);
  storeRocList(await j.control.now());
  plumbingOnBeforeLaunch();
  const p = j.page;
  const email = `plumber-${randomBytes(4).toString("hex")}@example.com`;
  await p.goto(BASE + "/b/signup");
  await expect(p.locator("#consent")).not.toBeChecked();
  await drive.type(p.getByLabel("Business name"), BUSINESS);
  await drive.type(p.getByLabel("ROC license number, if you have one"), "ROC100001");
  await drive.type(p.getByLabel("Email for job requests and picks"), email);
  await drive.type(p.locator("#google-link"), GOOGLE);
  await drive.type(p.locator("#yelp-link"), YELP);
  await drive.choose(p.locator("#cat-plumbing_repair"));
  await drive.choose(p.locator("#consent"));
  await drive.press(p.getByRole("button", { name: "Next: get your code" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("Where your code goes");
  const id = await boundBusiness(p);
  expect(id).toMatch(/^[0-9a-f-]{36}$/);
  j.businesses = [{ id, email, phone: RECORD_PHONE }];
  await drive.press(p.getByRole("button", { name: "Send the code" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("Show this business is yours");
  const response = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(RECORD_PHONE)}`);
  expect(response.status).toBe(200);
  const got = (await response.json() as { code: string }).code;
  expect(got).toBe(standInCode(RECORD_PHONE));
  await drive.type(p.getByLabel("6-digit code"), got);
  await drive.press(p.getByRole("button", { name: "Next" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("How far do you travel for jobs?");
}
/** BIZ-016/040/052/036: activate and verify actual mailbox and link persistence. */
export async function activate(j: Journey, drive: Driver = MOUSE): Promise<void> {
  const b = j.businesses[0];
  if (!b) throw new Error("signup did not bind a business");
  const p = j.page;
  await drive.type(p.getByLabel("Base ZIP code"), "86403");
  await drive.type(p.locator("#radius"), "25");
  await drive.press(p.getByRole("button", { name: "Next" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("Check your email for a code");
  const message = await mail(j, b.email, (e) => /code/i.test(e.subject));
  const code = /\b\d{6}\b/.exec(message.text)?.[0];
  if (!code) throw new Error("delivered mailbox code absent");
  await drive.type(p.getByLabel("6-digit code"), code);
  await drive.press(p.getByRole("button", { name: "Next" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("You're signed up");
  expect(psql(`SELECT status FROM businesses.business WHERE id='${b.id}'`)).toBe("active");
  expect(psql(`SELECT count(*) FROM businesses.signup WHERE business_id='${b.id}' AND code_done AND match_passed`)).toBe("1");
  expect(psql(`SELECT count(*) FROM businesses.mailbox_check WHERE business_id='${b.id}' AND verified_at IS NOT NULL`)).toBe("1");
  expect(psql(`SELECT google_url || '|' || yelp_url FROM businesses.review_link WHERE business_id='${b.id}'`)).toBe(`${GOOGLE}|${YELP}`);
  expect(psql(`SELECT count(*) FROM licensing.license_check c JOIN licensing.agency_record a ON a.source=c.source AND a.list_date=c.list_date AND a.license_number=c.license_number WHERE c.business_id='${b.id}' AND a.class_code='R-37' AND c.license_number='ROC100001' AND c.status='active'`)).toBe("1");
  expect(psql(`SELECT coalesce((SELECT channel FROM businesses.notice_channel WHERE business_id='${b.id}'),'email')`)).toBe("email");
  await mail(j, b.email, (e) => /welcome/i.test(e.subject + e.text));
  await jobChoices(j, b, drive);
  expect(psql(`SELECT count(*) FROM businesses.job_type_choice WHERE business_id='${b.id}' AND category='plumbing_repair' AND job_type='faucet replacement'`)).toBe("1");
}
/** SEC-004, SEC-026: the served emailed sign-in link and its new-device code (by email: no texting phone). */
async function signInByEmail(j: Journey, b: Candidate, drive: Driver): Promise<void> {
  const p = j.page, seen = new Set((await j.control.sentEmails({ to: b.email })).map((m) => m.id));
  await drive.type(p.getByLabel("Email address"), b.email);
  await drive.press(p.getByRole("button", { name: "Email me a sign-in link" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("Check your email");
  const link = await mail(j, b.email, (e) => !seen.has(e.id) && /\/b\/sign-in\/[0-9a-f]+/.test(e.text));
  await p.goto(BASE + pathFrom(link.text, /\/b\/sign-in\/[0-9a-f]+/));
  await drive.press(p.getByRole("button", { name: "Sign in" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("Enter your sign-in code");
  await drive.type(p.getByLabel("Sign-in code"), await verifyPhone(j, b.email));
  await drive.press(p.getByRole("button", { name: "Sign in" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("You're signed in");
}
/** BIZ-049: the served emailed sign-in, then the capability step its done screen links to. */
async function jobChoices(j: Journey, b: Candidate, drive: Driver): Promise<void> {
  const p = j.page;
  await p.goto(BASE + "/b/sign-in");
  await signInByEmail(j, b, drive);
  await drive.press(p.getByRole("link", { name: "pick the jobs you want us to send you" }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("Pick the jobs we send you");
  await expect(p.getByRole("checkbox", { name: "faucet replacement" })).toBeChecked();
  await drive.choose(p.getByRole("checkbox", { name: "Lake Havasu City" }));
  await drive.choose(p.getByRole("radio", { name: "No limit" }));
  await drive.choose(p.locator("#recurring-no"));
  await drive.choose(p.locator("#after_hours-no"));
  await drive.press(p.getByRole("button", { name: "Check your answers" }));
  await drive.press(p.getByRole("button", { name: "Save and continue" }));
  await expect(p).toHaveURL(/\/b\/signup\/inbox$/);
}
/** Real SMS faucet job and card, no SQL-seeded job or quote. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- a page-free step keeps the Driver so T532 calls every step alike (D-5979)
export async function faucet(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  await cardDay(j.control);
  await start(j, "I bought a new kitchen faucet and need someone to put it in");
  const b = j.businesses[0];
  if (!b) throw new Error("missing signed-up business");
  await text(j, "86403");
  const got = (await messages(j)).filter((m) => !j.seen.has(m.id));
  got.forEach((m) => j.seen.add(m.id));
  const countTemplate = got.find((m) => m.template.startsWith("coverage_count_"))?.template;
  expect(got.map((m) => m.template).sort()).toEqual([countTemplate ?? "coverage_count", "how_soon"].sort());
  j.job = jobOf(j);
  const answers = ["2", "1", "5", "1", "1"];
  const questions = [/What is it about/, /Where is the water/, /water shut off/, /What kind of floor/, /Anything else/];
  for (const [i, answer] of answers.entries()) {
    const next = await say(j, answer, ["trade_question"]);
    expect(next[0]?.body).toMatch(questions[i] ?? /^$/);
  }
  await say(j, "Nothing else", ["photo_ask"]);
  await say(j, "No photo", ["name_address"]);
  await text(j, `${j.name} ${j.address}`);
  await notice(j, "card_link");
  await text(j, "SEND");
  const ours = j.businesses.map((c) => c.id);
  const cards = () => psql(`SELECT business_id FROM quotes.job_card WHERE job_id='${j.job}'`).split("\n").filter(Boolean);
  await expect.poll(() => ours.every((id) => cards().includes(id)), { timeout: 30_000 }).toBe(true);
  // Bystanders: other specs' active businesses in a full run get the card too (no per-trade cap); each is a real business row.
  const sent = cards();
  expect(new Set(sent).size).toBe(sent.length);
  expect(psql(`SELECT count(*) FROM businesses.business WHERE status='active' AND id IN ('${sent.join("','")}')`)).toBe(String(sent.length));
  expect(countTemplate).toBe(sent.length === 1 ? "coverage_count_one" : "coverage_count_many");
  await notice(j, "request_out");
}
/** CARD-022: next 5 p.m. in Arizona, always advance, never rewind. */
export async function digestSlot(control: Control): Promise<void> {
  const hour = 3_600_000, arizona = Date.parse(await control.now()) - 7 * hour;
  const day = arizona - (arizona % (24 * hour));
  const next = [17, 41].map((h) => day + h * hour).find((t) => t > arizona) ?? arizona;
  await control.advanceClock(Math.ceil((next - arizona) / 1000) + 60);
}
async function cardMail(j: Journey, b: Candidate): Promise<SentEmail> {
  const number = jobNumber(j);
  const card = await mail(j, b.email, (e) => /Quote by/i.test(e.subject + e.text) && new RegExp(`job ${number}\\b`, "i").test(e.subject + e.text));
  const emails = await j.control.sentEmails({ to: b.email });
  const welcome = emails.findIndex((e) => /welcome/i.test(e.subject + e.text));
  expect(welcome).toBeGreaterThanOrEqual(0);
  expect(emails.findIndex((e) => e.id === card.id)).toBeGreaterThan(welcome);
  return card;
}
/** CARD-020/022, PICK-007/053/052: use each recipient's real digest quote link. */
export async function firmQuote(j: Journey, drive: Driver = MOUSE, quoters = j.businesses.slice(0, 1)): Promise<void> {
  expect(quoters.length).toBeGreaterThan(0);
  expect(new Set(quoters.map((b) => b.id)).size).toBe(quoters.length);
  expect(quoters.every((b) => j.businesses.some((candidate) => candidate.id === b.id))).toBe(true);
  quoteOrder.set(j, [...quoters]);
  for (const b of j.businesses) await cardMail(j, b);
  await digestSlot(j.control);
  for (const [i, b] of quoters.entries()) await quoteFromDigest(j, b, i, drive);
  await notice(j, "first_quote");
  if (quoters.length > 1) await notice(j, "quote_update");
  expect(psql(`SELECT business_id FROM quotes.quote WHERE job_id='${j.job}' ORDER BY business_id`)).toBe(quoters.map((b) => b.id).sort().join("\n"));
  const latest = (await messages(j)).filter((m) => /\/q\/[0-9a-f]+/.test(m.body ?? "")).at(-1);
  if (!latest) throw new Error("actual quote-page link missing");
  j.path = pathFrom(latest.body ?? "", /\/q\/[0-9a-f]+/);
  await noBusinessContact(j);
}
async function quoteFromDigest(j: Journey, b: Candidate, i: number, drive: Driver): Promise<void> {
  const pattern = new RegExp(`/b/a/quote/${j.job}/[0-9a-f]+`);
  const digest = await mail(j, b.email, (e) => pattern.test(e.text + e.html));
  expect(QUOTE_LINK.test(digest.text + digest.html)).toBe(true);
  await j.page.context().clearCookies();
  await j.page.goto(BASE + pathFrom(digest.text + digest.html, pattern));
  await fillQuote(j, false, "Call 928-555-0183", drive);
  await expect(j.page.locator("#notes-error")).toBeVisible();
  expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("0");
  const note = i === 0 ? "Install the supplied fixture" : `Install fixture option ${String(i + 1)}`;
  await fillQuote(j, false, note, drive);
  expect(psql(`SELECT format || '|' || amount_cents || '|' || notes FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe(`firm|65000|${note}`);
}
/** PICK-045/050: actual homeowner Done text, original pick email, exact fee. */
export async function pickFirm(j: Journey, drive: Driver = MOUSE, n = 1): Promise<void> {
  await pickQuote(j, n, drive);
  await expect.poll(async () => (await homeownerTexts(j)).filter((body) => body.includes(`Done. ${BUSINESS} has your pick.`)).length, { timeout: 90_000 }).toBe(1);
  const m = await pickMail(j);
  expect(m.to).toContain(selected(j).email);
  expect(m.text + m.html).toContain("Can't take it");
  expect(pathFrom(m.text + m.html, CONFIRM_LINK).split("/")[4]).toBe(j.pick);
  await noBusinessContact(j);
  expect(psql(`SELECT amount_cents FROM payments.pick_fee WHERE pick_id='${j.pick}'`)).toBe("7500");
}
/** BIZ-015/FEE-030: exact CSV row in real database month, not advanced app month. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- a page-free step keeps the Driver so T532 calls every step alike (D-5979)
export async function statement(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  const b = j.selected;
  if (!b) throw new Error("missing selected business");
  expect(j.fee).toBe(7500);
  const expected = psql(`SELECT (recorded_at AT TIME ZONE 'America/Phoenix')::date || ',Introduction fee by job size,' || job_id || ',' || to_char(amount_cents::numeric/100,'FM999999990.00') FROM payments.ledger_entry WHERE business_id='${b.id}' AND job_id='${j.job}' AND kind='charge'`);
  expect(expected.length).toBeGreaterThan(0);
  const csv = await j.page.request.get(BASE + "/b/billing/statement.csv");
  expect(csv.status()).toBe(200);
  expect((await csv.text()).trimEnd()).toBe(`date,entry,job,amount\n${expected}`);
}
/** Separate real pick; HOLD, Away and BUSY are deferred to T960 (D-6797). */
export async function decline(j: Journey, prior: Journey, drive: Driver = MOUSE): Promise<void> {
  j.businesses = prior.businesses;
  const before = state(prior);
  proof.set(j, { ...before, logs: LOGS.map(logBoundary), captures: [] });
  await nextMorning(j.control);
  await faucet(j);
  await firmQuote(j, drive);
  await pickFirm(j, drive);
  expect(j.job).not.toBe(prior.job);
  expect(j.pick).not.toBe(prior.pick);
  const m = await pickMail(j);
  const cant = pathFrom(m.text + " " + m.html, /\/b\/picks\/[0-9a-f-]+\/cant-take/);
  expect(cant.split("/")[3]).toBe(j.pick);
  await captureStage(j, "preRelease", PICKED);
  // PICK-050: the Confirm review step's link; the emailed sign-in link's cap counts real time (D-6485).
  await confirmReview(j, drive);
  await sentinelPreRelease(j, j.page);
  const link = j.page.getByRole("main").getByRole("link", { name: "Can't take it" });
  expect(await link.getAttribute("href")).toBe(cant);
  await drive.press(link);
  await drive.press(j.page.getByRole("button", { name: /Can't take it/ }));
  await expect.poll(() => psql(`SELECT status FROM jobs.job WHERE id='${j.job}'`)).toBe("quotes_ready");
  await expect.poll(async () => (await homeownerTexts(j)).filter((body) => body.includes(`${BUSINESS} couldn't take it this time`)).length, { timeout: 90_000 }).toBe(1);
}

/** Real scoped captures: no manufactured activity or authorization. */
function capture(surface: Capture["surface"], stage: Stage, text: string, run: string): Capture {
  expect(text.length).toBeGreaterThan(0);
  return { surface, stage, text, run, start: 0, end: Buffer.byteLength(text), complete: true,
    observedActivity: true, authorizedRelease: false };
}
function vault(j: Journey): Sentinel {
  const key = Buffer.from(keyedSecrets().vaultKey.split(":")[1] ?? "", "base64");
  const read = (column: "name" | "phone" | "address"): string => {
    const bytes = Buffer.from(psql(`SELECT encode(${column},'hex') FROM privacy.contact WHERE id='${j.contact}'`), "hex");
    expect(bytes.length).toBeGreaterThan(30);
    expect(bytes.readUInt16BE(0)).toBe(1);
    const cipher = createDecipheriv("aes-256-gcm", key, bytes.subarray(2, 14));
    cipher.setAAD(Buffer.from(`privacy.contact|${column}|${j.contact}|v1`));
    cipher.setAuthTag(bytes.subarray(-16));
    return Buffer.concat([cipher.update(bytes.subarray(14, -16)), cipher.final()]).toString("utf8");
  };
  return { name: read("name"), phone: read("phone"), address: read("address") };
}
/** Real activity each log shows in a window: no log line names a job, so these are stage markers (T958). */
type Activity = readonly [string | undefined, string | undefined];
const PICKED = ['"route":"/webhooks/twilio/sms"', '"kind":"picks.pick_made"'] as const;
/**
 * D-6922: a pick made on the quote page posts no Twilio form and the keyed web binary logs no line for
 * it, so a web-and-email journey passes this to `pay` (no keyed-web capture, residual T958, as PAID).
 */
export const PICKED_ON_PAGE: Activity = [undefined, '"kind":"picks.pick_made"'];
/** After the press the keyed web binary logs no line at all for this journey (residual, T958). */
const PAID = [undefined, '"kind":"picks.accepted_quote"'] as const;
const DECLINED = [undefined, '"kind":"jobs.homeowner_text"'] as const;
async function captureStage(j: Journey, stage: Stage, activity: Activity): Promise<void> {
  const evidence = state(j), run = process.env.E2E_PROOF_RUN ?? "";
  expect(run).toMatch(/^[0-9a-f]{32}$/);
  const dump = spawnSync("pg_dump", [process.env.DATABASE_URL ?? "", "--data-only"], { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 });
  expect(dump.status).toBe(0);
  expect(dump.stdout.includes(j.job)).toBe(true);
  evidence.captures.push(capture("database", stage, dump.stdout, run));
  const card = psql(`SELECT card_text FROM quotes.shown_card WHERE job_id='${j.job}'`);
  expect(card).toMatch(/faucet/i);
  evidence.captures.push(capture("jobCard", stage, card, run));
  for (const b of j.businesses) {
    const emails = (await j.control.sentEmails({ to: b.email })).filter((m) => !evidence.emails.has(m.id));
    expect(emails.some((m) => /Quote by/i.test(m.subject + m.text))).toBe(true);
    // PICK-024 forbids contact details even in post-release email bodies.
    evidence.captures.push(capture("businessMessage", stage, JSON.stringify(emails), run));
  }
  for (const [i, source] of LOGS.entries()) {
    const begin = evidence.logs[i];
    if (!begin) throw new Error("missing log boundary");
    // Require a job-specific activity marker; do not use startup noise as proof.
    const marker = activity[i];
    if (marker !== undefined) evidence.captures.push(captureLog(source, begin, stage, marker));
  }
  evidence.logs = LOGS.map(logBoundary);
}
interface Charge { id: string; metadata?: { pick_id?: string }; status: string; amount: number; amount_refunded: number }
async function providerMoney(j: Journey): Promise<Money[]> {
  const charges = await allProviderRows<Charge>(async (after) => {
    const params = new URLSearchParams({ "created[gte]": "0", limit: "100" });
    if (after !== undefined) params.set("starting_after", after);
    const reply = await j.page.request.get(`${STAND_IN}/stripe/v1/charges?${params.toString()}`, { headers: { authorization: `Bearer sk_test_${"e2e".repeat(4)}` } });
    expect(reply.status()).toBe(200);
    return await reply.json() as { data: Charge[]; has_more: boolean };
  });
  const rows = charges.filter((c) => c.metadata?.pick_id === j.pick);
  expect(rows.every((c) => c.status === "succeeded" && c.amount_refunded === 0)).toBe(true);
  return rows.map((c) => ({ kind: "charge", cents: c.amount, reference: j.pick }));
}
async function noticeProof(j: Journey, paid: boolean): Promise<{ want: Notice[]; got: Notice[] }> {
  const want: Notice[] = [], got: Notice[] = [], number = jobNumber(j);
  const b = selected(j);
  if (paid) await mail(j, b.email, (m) => new RegExp(`Job ${number} is confirmed`, "i").test(m.subject + m.text));
  for (const candidate of j.businesses) {
    const emails = await j.control.sentEmails({ to: candidate.email });
    const tests = [{ kind: "digest", pattern: new RegExp(`/b/a/quote/${j.job}/[0-9a-f]+`), marker: QUOTE_LINK, expected: 1 },
      { kind: "card", pattern: new RegExp(`job ${number}\\b`, "i"), marker: /Quote by/i, expected: 1 },
      { kind: "pick", pattern: new RegExp(`picked your quote for job ${number}\\b`, "i"), marker: /Accept by/i, expected: candidate.id === b.id ? 1 : 0 },
      { kind: "release", pattern: new RegExp(`job ${number} is confirmed`, "i"), marker: /confirmed/i, expected: paid && candidate.id === b.id ? 1 : 0 }];
    for (const rule of tests) {
      for (let n = 0; n < rule.expected; n++) want.push({ kind: rule.kind, recipient: candidate.email });
      for (const email of emails.filter((m) => rule.pattern.test(m.subject + m.text) && rule.marker.test(m.subject + m.text))) {
        expect(email.to).toContain(candidate.email);
        got.push({ kind: rule.kind, recipient: candidate.email });
      }
    }
  }
  want.push({ kind: "done", recipient: j.from });
  if (!paid) want.push({ kind: "declined", recipient: j.from });
  for (const body of await homeownerTexts(j)) {
    if (body.includes(`${BUSINESS} has your pick`)) got.push({ kind: "done", recipient: j.from });
    if (body.includes(`${BUSINESS} couldn't take it this time`)) got.push({ kind: "declined", recipient: j.from });
  }
  return { want, got };
}
async function noDuplicate(j: Journey): Promise<void> {
  const queued = await messages(j);
  expect(queued.some((m) => m.template === "first_quote")).toBe(true);
  expect(new Set(queued.map((m) => m.key)).size).toBe(queued.length);
  expect(psql(`SELECT count(*) FROM (SELECT template_id,recipient_id,subject_ids FROM messaging.outbox WHERE recipient_id='${j.contact}' GROUP BY 1,2,3 HAVING count(*)>1) d`)).toBe("0");
  const bodies = await homeownerTexts(j);
  expect(bodies.length).toBeGreaterThan(0);
  expect(new Set(bodies).size).toBe(bodies.length);
  await noBusinessContact(j);
}
/** Positive exact outcomes and audits for each distinct job. */
async function closeOutcome(j: Journey, paid: boolean): Promise<void> {
  const b = selected(j), run = process.env.E2E_PROOF_RUN ?? "";
  const expectedMoves = ["intake|open", "open|quotes_ready", "quotes_ready|awaiting_confirm", ...(paid ? ["awaiting_confirm|payment_pending", "payment_pending|connected"] : ["awaiting_confirm|quotes_ready"])];
  const actualMoves = psql(`SELECT from_status || '|' || to_status FROM jobs.status_history WHERE job_id='${j.job}' ORDER BY id`).split("\n");
  expect(actualMoves).toEqual(expectedMoves);
  expect(psql(`SELECT id FROM picks.pick WHERE job_id='${j.job}'`)).toBe(j.pick);
  expect(psql(`SELECT count(*) FROM ops.audit_log WHERE action='picks.picked' AND subject_id='${j.pick}'`)).toBe("1");
  const audit = (transition: string): Audit => ({ action: "status_changed", subject: j.job, transition });
  const actualAudits = psql(`SELECT from_status || '|' || to_status FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND action='status_changed' ORDER BY id`).split("\n");
  expect(actualAudits).toEqual(expectedMoves);
  const ledger = JSON.parse(psql(`SELECT coalesce(json_agg(json_build_object('kind',kind,'cents',amount_cents,'reference','${j.job}')), '[]') FROM payments.ledger_entry WHERE job_id='${j.job}'`)) as Money[];
  const released = psql(`SELECT business_id FROM picks.release WHERE pick_id='${j.pick}'`).split("\n").filter(Boolean);
  const provider = await providerMoney(j), notices = await noticeProof(j, paid);
  const want: Expected = { outcome: paid ? "paid" : "declined", notices: notices.want,
    provider: paid ? [{ kind: "charge", cents: 7500, reference: j.pick }] : [],
    ledger: paid ? [{ kind: "charge", cents: 7500, reference: j.job }] : [],
    releases: paid ? [b.id] : [], audits: expectedMoves.map(audit) };
  await captureStage(j, paid ? "postRelease" : "preRelease", paid ? PAID : DECLINED);
  const fake = { name: j.name, phone: j.from, address: j.address };
  const jobStatus = psql(`SELECT status FROM jobs.job WHERE id='${j.job}'`);
  expect(jobStatus).toBe(paid ? "connected" : "quotes_ready");
  const observed = { outcome: jobStatus === "connected" ? "paid" as const : "declined" as const, notices: notices.got, provider, ledger, releases: released,
    audits: actualAudits.map(audit), vault: vault(j), run, captures: state(j).captures };
  expect(closing(b.id, j.pick, j.job).charges).toBe(paid ? 1 : 0);
  await noDuplicate(j);
  proveJourney(fake, run, want, observed);
  for (const row of observed.captures) {
    const planted = { ...row, text: `${row.text}${fake.phone}`, end: row.end + Buffer.byteLength(fake.phone) };
    expect(() => { proveJourney(fake, run, want, { ...observed, captures: [planted, ...observed.captures] }); }).toThrow(/sentinel leak/);
  }
}
/** Paid closer for mouse and keyboard callers. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- a page-free step keeps the Driver so T532 calls every step alike (D-5979)
export async function closingChecks(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  await closeOutcome(j, true);
}
/** Independent M06 no-charge closer; never treats an empty money log as sufficient. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- a page-free step keeps the Driver so T532 calls every step alike (D-5979)
export async function closingNoCharge(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  await closeOutcome(j, false);
}

/** TD-PRIV-02 (T970): the sentinel run's inventory and fixture; absent, every step runs exactly as before. */
const sentinels = new WeakMap<Journey, { inventory: Inventory; fixture: number }>();
/** Her faucet request's texts up to the Confirm review page (`faucet`'s replies, `firmQuote`, her page pick). */
const J2_TEXTS = ["consent", "zip_question", "how_soon", "coverage_count_one", ...Array<string>(5).fill("trade_question"), "photo_ask", "name_address", "card_link", "request_out", "first_quote"];
/** One business email `template` naming `subjects` (D-6967). */
function mailTo(template: string, subjects: readonly string[]): Declared {
  return { surface: "email", template, subjects };
}
/**
 * A pre-release checkpoint on the business Confirm review page, before the press or Can't take it,
 * declaring what the steps sent: her texts; the business's card notice, open-cards digest and pick
 * notice for this job, and on the first request also `signup`'s and `activate`'s mailbox code,
 * welcome and two sign-in emails.
 */
async function sentinelPreRelease(j: Journey, p: Page): Promise<void> {
  const run = sentinels.get(j);
  if (run === undefined) return;
  run.inventory.homeowner(run.fixture, j.contact, j.job, [...textsAbout(j.job, J2_TEXTS), { surface: "sms", template: "page_pick_done", subjects: [j.job, j.pick] }]);
  const account = (b: string): Declared[] => run.fixture === 0 ? [mailTo("business_mailbox_code", []), mailTo("business_welcome", [b]), mailTo("business_signin_link", []), mailTo("business_signin_link", [])] : [];
  for (const b of j.businesses) run.inventory.business(b.id, j.job, [...account(b.id), cardNotice(b.id, j.job), mailTo("picks.open_cards_email", [b.id]), mailTo("pick_notice", [b.id, j.pick])]);
  run.inventory.page("card", "business", selected(j).id, j.job, await p.content());
  await run.inventory.checkpoint("pre-release", [j.job]);
}
/**
 * D-7632: two messages still queued when `decline` ends, so the closing checkpoint passed only if it beat the senders: the
 * declined pick's one lapse text (PICK-046) and, a day after `paid`'s release, its business's no-call reminder (TXT-026).
 * The app clock moves a minute a try until both are sent; then each is declared.
 */
async function sentinelLate(paid: Journey, declined: Journey, inventory: Inventory): Promise<void> {
  await expect.poll(async () => {
    await declined.control.advanceClock(60);
    return psql(`SELECT (SELECT string_agg(status, ',') FROM messaging.outbox WHERE template_id='pick_lapsed' AND '${declined.pick}'::uuid = ANY(subject_ids))
      || '|' || (SELECT string_agg(status, ',') FROM messaging.email_outbox WHERE template_id='business_no_call_reminder' AND '${paid.pick}'::uuid = ANY(subject_ids))`);
  }, { timeout: 90_000, intervals: [1_000] }).toBe("sent|sent");
  inventory.homeowner(1, declined.contact, declined.job, [{ surface: "sms", template: "pick_lapsed", subjects: [declined.job, declined.pick] }]);
  inventory.business(selected(paid).id, paid.job, [mailTo("business_no_call_reminder", [selected(paid).id, paid.job, paid.pick])]);
}
/** The J2 spec's paid and declined paths for the two sentinel fixtures, then the closing checkpoint. */
export async function runSentinelJourney(options: JourneyOptions): Promise<void> {
  const [c, d] = [fixtureAt(options.fixtures, 0), fixtureAt(options.fixtures, 1)];
  const inventory = new Inventory(options);
  const j = journey(options.page, options.control, c.phone, `${c.first} ${c.last}`, c.address);
  const other = journey(options.page, options.control, d.phone, `${d.first} ${d.last}`, d.address);
  sentinels.set(j, { inventory, fixture: 0 });
  sentinels.set(other, { inventory, fixture: 1 });
  try {
    await signup(j);
    await activate(j);
    await faucet(j);
    await firmQuote(j);
    await pickFirm(j);
    await pay(j);
    inventory.homeowner(0, j.contact, j.job, [{ surface: "sms", template: "whos_calling", subjects: [j.job, j.pick] }]);
    inventory.business(selected(j).id, j.job, [mailTo("charge_receipt", [j.pick]), mailTo("release_notice", [selected(j).id, j.pick])]);
    await statement(j);
    await closingChecks(j);
    await decline(other, j);
    await closingNoCharge(other);
    await sentinelLate(j, other, inventory);
    inventory.page("released-view", "business", selected(j).id, j.job, await options.page.content(), 0);
    await inventory.checkpoint("closing");
  } finally {
    sentinels.delete(j);
    sentinels.delete(other);
  }
}
