/// <reference types="node" />
import { createDecipheriv, createHash, createHmac, randomBytes, randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { expect, type Browser, type Page } from "@playwright/test";
import type { Control } from "./fixtures";
import { MOUSE, type Driver } from "./j3";
import { STAND_IN, deliverSuccess } from "./j2";
import { blindIndex, keyedIdSecret, keyedUrl, openAsOwner, psql, seal, seedPick, type Seeded } from "./keyed";
import { ownerCode, signInOwner } from "./owner_session";
import { captureLog, logBoundary, proveJourney, type Capture, type Expected, type Sentinel } from "./journey_proof";
import { keyedSecrets } from "./webserver";
import { fixtureAt, seedContact, type Canary, type JourneyOptions } from "./sentinel_helpers";
import { cardNotice, contactByPhone, contactOfJob, Inventory, lapseNotice, textsAbout } from "./sentinel_inventory";
import { keyedTextIn } from "./twilio_signature";
const BASE = keyedUrl();
const STRIPE_AUTH = { authorization: `Bearer sk_test_${"e2e".repeat(4)}` };
const BRAND = JSON.parse(readFileSync("app/core/data/brand.json", "utf8")) as { display_name: string; short_name: string };
const SAFETY_TEXT = (JSON.parse(readFileSync("app/messaging/templates/en.json", "utf8")) as { emergency_911: { text: string } })
  .emergency_911.text.replaceAll("{brand_short}", BRAND.short_name).replaceAll("{brand}", BRAND.display_name);
const HOMEOWNER_LINE = "+15005550006";
const CALL_BACK_KINDS = "('messaging.call_back_due', 'intake.call_back', 'intake.call_back_urgent')";
const [MINUTE, HOUR] = [60, 3600];
export const modeState = (): string =>
  psql(`SELECT texting_on || '|' || launch_channel || '|' || line_state FROM messaging.mode_state
    WHERE audience = 'homeowner' ORDER BY seq DESC LIMIT 1`) || "true|sms|working";
export interface Before { mode: string; banner: boolean }
export const before = (): Before => ({ mode: modeState(), banner: bannerShown() });
const bannerShown = (): boolean => psql("SELECT shown FROM ops.status_banner ORDER BY id DESC LIMIT 1") === "t";
interface RequestFixture { contact: string; job: string; fake: Sentinel; business: string }
interface Retry extends RequestFixture { outbox: string; body: string }
export interface J4 {
  page: Page; control: Control; drive: Driver;
  auditFrom: number;
  retries: Retry[];
  textsAtSuspension: number; // the carrier's sent-log length when the owner records the suspension (TXT-022)
  modeFrom: number; // the newest `messaging.mode_state` seq before the run
  queuedFrom: string; textsAtSwitch: number; // the outbox's newest `created_at` and the carrier's sent-log length at the switch to web-and-email (D-5657, TD-TXT-15)
  callBacks: number; // open call-back alerts before the run
  pick?: Seeded;
  logs: { web: ReturnType<typeof logBoundary>; worker: ReturnType<typeof logBoundary> };
  later?: RequestFixture;
  web: { gas: string; chat: string }; // the fresh fake web-chat homeowners of steps 2 and 4
  cards: string[]; businessPages: string[];
  emailsFrom: number; textsFrom: number; businessMail: string;
}
export async function begin(page: Page, control: Control, drive: Driver = MOUSE): Promise<J4> {
  page.setDefaultTimeout(30_000);
  return {
    page, control, drive, retries: [], textsAtSuspension: 0, queuedFrom: "", textsAtSwitch: 0, web: { gas: "", chat: "" }, businessMail: "", cards: [], businessPages: [],
    logs: { web: logBoundary("keyed-web"), worker: logBoundary("worker") },
    emailsFrom: (await control.sentEmails()).length, textsFrom: (await control.sentTexts()).length,
    auditFrom: Number(psql("SELECT coalesce(max(id), 0) + 1 FROM ops.audit_log")),
    modeFrom: Number(psql("SELECT coalesce(max(seq), 0) FROM messaging.mode_state")),
    callBacks: Number(psql(`SELECT count(*) FROM ops.alert WHERE kind IN ${CALL_BACK_KINDS} AND resolved_at IS NULL`)),
  };
}
async function submit(page: Page, drive: Driver, name: string): Promise<void> {
  const answered = page.waitForResponse((r) => r.request().method() === "POST" && r.url().startsWith(`${BASE}/owner/`));
  await drive.press(page.getByRole("button", { name }));
  expect((await answered).status(), `the POST of "${name}"`).toBeLessThan(400);
  await page.waitForLoadState();
}
/**
 * The session and wall time of the run's last passed step-up. The owner door runs on the system clock, keeps a factor fresh
 * 5 minutes and admits 5 step-ups a session and 10 an address an hour (SEC-043, SEC-020, D-4294), which J3's and J4's
 * step-ups together passed in the late project; so J4 steps up again only for a new session or once 3 minutes are gone (D-5714).
 */
const steppedUp = { session: "", at: 0 };
const OWNER_COOKIE = "__Host-laftly-session"; // owner_session.ts's SESSION_COOKIE
async function ownerHome(page: Page, drive: Driver): Promise<void> {
  await signInOwner(page, BASE);
  const session = (await page.context().cookies()).find((c) => c.name === OWNER_COOKIE)?.value ?? "";
  if (session === "" || session !== steppedUp.session || Date.now() - steppedUp.at > 3 * MINUTE * 1000) {
    await page.goto(`${BASE}/owner/step-up`);
    await drive.type(page.getByLabel("Code", { exact: true }), await ownerCode());
    const at = Date.now();
    await drive.press(page.getByRole("button", { name: "Check code" }));
    await expect(page.locator("#step-up-done")).toHaveText(/That worked/);
    Object.assign(steppedUp, { session, at });
  }
  await page.goto(`${BASE}/owner/home`);
}
async function channel(page: Page, drive: Driver, web: boolean): Promise<void> {
  await drive.choose(page.getByLabel(web ? "Web and email only" : "By text"));
  await submit(page, drive, "Save launch channel");
  expect(modeState().split("|")[1]).toBe(web ? "web_and_email" : "sms");
}
async function texting(page: Page, drive: Driver, on: boolean): Promise<void> {
  if (modeState().startsWith(String(!on))) await submit(page, drive, `Turn homeowner texting ${on ? "on" : "off"}`);
  await expect(page.locator("#homeowner-texting")).toContainText(`Texting to homeowners is ${on ? "on" : "off"}.`);
}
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
      await texting(page, MOUSE, false); // only switch_on makes a restored line working (D-6650)
      await texting(page, MOUSE, true);
    }
    await channel(page, MOUSE, launch === "web_and_email");
    await texting(page, MOUSE, on === "true");
    if (line === "suspended" && !modeState().endsWith("|suspended")) await submit(page, MOUSE, "Yes, record the suspension");
    if (!was.banner && bannerShown()) await submit(page, MOUSE, "Hide the status banner");
    expect(before()).toEqual(was);
  } finally { await context.close(); }
}
/**
 * To the next 9 a.m. Arizona unless it is 9 a.m. to 4 p.m. now. Step 1 moves the clock over half an hour with a card still
 * unquoted, so a later start would reach the 5 p.m. open-cards email (CARD-022), as J1's `cardDay` avoids (D-7632).
 */
async function sendingHours(control: Control): Promise<void> {
  const d = new Date(await control.now());
  const seconds = ((d.getUTCHours() + 17) % 24) * HOUR + d.getUTCMinutes() * MINUTE + d.getUTCSeconds();
  if (seconds < 9 * HOUR || seconds > 16 * HOUR) await control.advanceClock((9 * HOUR - seconds + 24 * HOUR) % (24 * HOUR));
}
/**
 * Precondition, as J1's `seedHvacBusinesses`: retires earlier fixture coolers, then one active HVAC business in town, R-39 on
 * the latest ROC list. The list and the check are dated by the app clock (D-3889): the earlier late journeys move it days past
 * the database's `now()` and an older first list, and a card needs a check within 72 hours by that clock (LIC-008, D-5714).
 */
async function seedCooling(control: Control): Promise<string> {
  const [mailbox, address] = [randomUUID(), `j4-cooling-${randomBytes(3).toString("hex")}@example.invalid`];
  const at = await control.now(), day = new Date(Date.parse(at) - 7 * HOUR * 1000).toISOString().slice(0, 10);
  const license = `ROC${String(100_000 + Math.floor(Math.random() * 899_999))}`;
  psql(`UPDATE businesses.business SET status = 'removed', status_changed_at = now()
    WHERE status <> 'removed' AND id IN (SELECT business_id FROM businesses.business_name WHERE business_name LIKE 'Sample E2E Cooling %')`);
  // D-6981: the daily list run may insert the same (source, list_date) first; the seed then yields to it.
  psql(`INSERT INTO licensing.list_import (source, list_date, rows_recorded, rows_skipped)
    SELECT 'roc', '${day}'::date, 0, 0 WHERE NOT EXISTS (SELECT 1 FROM licensing.list_import WHERE source = 'roc' AND list_date >= '${day}'::date)
    ON CONFLICT (source, list_date) DO NOTHING`);
  psql(`WITH x AS (INSERT INTO privacy.business_mailbox (id, address) VALUES ('${mailbox}', decode('${seal("privacy.business_mailbox", "address", mailbox, address).toString("hex")}', 'hex'))),
    b AS (INSERT INTO businesses.business (id, status, created_at, status_changed_at) VALUES ('${randomUUID()}', 'active', now(), now()) RETURNING id),
    m AS (INSERT INTO businesses.team_member (business_id, mailbox_id, is_owner, cards_and_quotes, confirm_and_billing, added_at) SELECT id, '${mailbox}', true, true, true, now() FROM b),
    w AS (INSERT INTO businesses.welcome (business_id, requested_at, sent_at) SELECT id, now(), now() FROM b),
    nm AS (INSERT INTO businesses.business_name (business_id, business_name, changed_at) SELECT id, 'Sample E2E Cooling J4 ${randomBytes(3).toString("hex")} LLC', now() FROM b),
    t AS (INSERT INTO businesses.town (business_id, town) SELECT id, 'lake_havasu_city' FROM b),
    c AS (INSERT INTO businesses.job_type_choice (business_id, category, job_type) SELECT id, 'hvac_repair', 'AC not cooling' FROM b),
    li AS (SELECT id, list_date FROM licensing.list_import WHERE source = 'roc' ORDER BY list_date DESC LIMIT 1),
    ar AS (INSERT INTO licensing.agency_record (import_id, source, list_date, license_number, class_code, status) SELECT li.id, 'roc', li.list_date, '${license}', 'R-39', 'active' FROM li)
    INSERT INTO licensing.license_check (business_id, source, license_number, list_date, status, checked_at) SELECT b.id, 'roc', '${license}', li.list_date, 'active', '${at}'::timestamptz FROM b, li`);
  return address;
}
function contactOf(phone: string): string {
  return psql(`SELECT contact_id FROM privacy.contact_index WHERE purpose = 'homeowner-phone'
    AND digest = decode('${blindIndex("homeowner-phone", phone).toString("hex")}', 'hex')`);
}
async function homeowner(j: J4, phone: string, email?: string, fixture?: number): Promise<RequestFixture> {
  const letters = () => randomBytes(5).toString("hex").replace(/[0-9]/g, (n) => String.fromCharCode(103 + Number(n)));
  const run = sentinelRuns.get(j), canary = run === undefined || fixture === undefined ? undefined : fixtureAt(run.options.fixtures, fixture);
  const fake: Sentinel = canary !== undefined ? { ...seedContact(canary, email !== undefined), phone } : { phone, name: `Nora${letters()} Sample${letters()}`, address: `${String(100 + Math.floor(Math.random() * 800))} Juniper${letters()} Street`, ...(email === undefined ? {} : { email }) };
  expect(contactOf(phone), "fresh fake homeowner").toBe("");
  for (const reply of ["AC blowing warm air", "86403", "2", "1", "1", "1", "2", "Nothing else", "No photo", `${fake.name} ${fake.address}`, "SEND"]) {
    expect(await keyedTextIn(phone, reply, HOMEOWNER_LINE)).toBe(200);
  }
  const contact = contactOf(phone);
  expect(contact).toMatch(/^[0-9a-f-]{36}$/);
  const job = psql(`SELECT c.job_id FROM intake.conversation c JOIN intake.homeowner h ON h.id = c.homeowner_id WHERE h.contact_id = '${contact}' AND c.job_id IS NOT NULL`);
  expect(job).toMatch(/^[0-9a-f-]{36}$/);
  await expect.poll(() => psql(`SELECT count(*) FROM quotes.job_card WHERE job_id = '${job}'`), { timeout: 60_000 }).not.toBe("0");
  const business = psql(`SELECT business_id FROM quotes.job_card WHERE job_id = '${job}' ORDER BY business_id LIMIT 1`);
  expect(business).toMatch(/^[0-9a-f-]{36}$/);
  j.cards.push(psql(`SELECT row_to_json(c) FROM quotes.job_card c WHERE job_id = '${job}'`));
  await j.control.advanceClock(MINUTE); // messaging.send_due runs once a minute on the app clock
  await expect.poll(() => psql(`SELECT count(*) FILTER (WHERE status = 'sent') || '/' || count(*) FROM messaging.outbox WHERE recipient_id = '${contact}'`), { timeout: 90_000 }).toMatch(/^([1-9]\d*)\/\1$/);
  // Setup (D-5710): her vault email, sealed as `privacy::api::store_shared_email` seals it; no served path stores one before a pick.
  if (email !== undefined) psql(`UPDATE privacy.contact SET email = decode('${seal("privacy.contact", "email", contact, email).toString("hex")}', 'hex') WHERE id = '${contact}'`);
  if (run !== undefined && fixture !== undefined) { run.homeowner(fixture, contact, job, textsAbout(job, J4_INTAKE)); run.business(business, job, [cardNotice(business, job)]); }
  return { contact, job, fake, business };
}
async function quoteFrom(j: J4, r: RequestFixture): Promise<void> {
  const at = await j.control.now(), token = randomBytes(32).toString("hex");
  const hash = sha256(`action:quote:${r.job}:${token}`);
  psql(`INSERT INTO portals.login_link (token_sha256, member_id, business_id, created_at, expires_at)
    SELECT decode('${hash}', 'hex'), id, business_id, '${at}'::timestamptz - interval '1 day', '${at}'::timestamptz + interval '2 hours' FROM businesses.team_member WHERE business_id = '${r.business}' AND is_owner`);
  const context = await j.page.context().browser()?.newContext();
  if (context === undefined) throw new Error("no browser");
  try {
    const page = await context.newPage();
    await page.goto(`${BASE}/b/a/quote/${r.job}/${token}`);
    j.businessPages.push(await page.content());
    // Sentinel (D-6973): the link is the unchanged journey's setup row above; the evidence is this served page, never the token.
    sentinelRuns.get(j)?.page("card", "business", r.business, r.job, await page.content());
    await j.drive.type(page.getByLabel("Visit fee ($)"), "89");
    await j.drive.type(page.getByLabel(/^Note for the homeowner/), "Diagnostic visit, sample wording");
    for (const [name, value] of [["trip_fee", "none"], ["parts", "on_site"], ["permit", "not_needed"], ["may_change", "no"], ["visit_part", "morning"], ["spanish", "no"]] as const) await j.drive.choose(page.locator(`input[name="${name}"][value="${value}"]`));
    await j.drive.type(page.getByLabel("Date", { exact: true }), new Date(Date.parse(at) + 86_400_000).toISOString().slice(0, 10));
    await j.drive.press(page.getByRole("button", { name: /^Send quote for job \d+$/ }));
    await expect.poll(() => psql(`SELECT count(*) FROM quotes.quote WHERE job_id = '${r.job}' AND business_id = '${r.business}'`)).toBe("1");
  } finally { await context.close(); }
}
async function firstQuote(j: J4, r: RequestFixture): Promise<Retry> {
  await quoteFrom(j, r);
  const row = () => psql(`SELECT id || '|' || coalesce(body, '') FROM messaging.outbox WHERE recipient_id = '${r.contact}' AND template_id = 'first_quote' AND '${r.job}'::uuid = ANY(subject_ids)`);
  await expect.poll(row, { timeout: 60_000 }).toMatch(/^[0-9a-f-]{36}\|.+/);
  const [outbox = "", ...body] = row().split("|");
  return { ...r, outbox, body: body.join("|") };
}
const retryRow = (r: Retry): string =>
  psql(`SELECT failures || '|' || coalesce(outcome, '') FROM messaging.text_retry WHERE outbox_id = '${r.outbox}'`);
async function failFourTimes(j: J4): Promise<void> {
  for (const r of j.retries) await expect.poll(() => retryRow(r), { timeout: 90_000 }).toBe("1|");
  for (const failures of [2, 3, 4]) {
    await j.control.advanceClock(10 * MINUTE);
    for (const r of j.retries) await expect.poll(() => retryRow(r).split("|")[0], { timeout: 90_000 }).toBe(String(failures));
  }
}
export async function step1Retries(j: J4): Promise<void> {
  await ownerHome(j.page, j.drive);
  await channel(j.page, j.drive, false);
  await texting(j.page, j.drive, true);
  await sendingHours(j.control);
  j.businessMail = await seedCooling(j.control);
  const run = sentinelRuns.get(j), canary = (i: number): Canary | undefined => run === undefined ? undefined : fixtureAt(run.options.fixtures, i);
  const slot = (i: number): number | undefined => run === undefined ? undefined : i;
  const email = canary(0)?.email ?? `j4-retry-${randomBytes(3).toString("hex")}@example.invalid`;
  const phones = Array.from({ length: 30 }, (_, n) => `+192855501${String(70 + n)}`).filter((phone) => contactOf(phone) === "");
  const [first, second, later, gas, chat] = phones.slice(-5);
  if (first === undefined || second === undefined || later === undefined || gas === undefined || chat === undefined) throw new Error("no unused fake numbers");
  j.web = { gas, chat };
  const requests = [await homeowner(j, canary(0)?.phone ?? first, email, slot(0)), await homeowner(j, canary(1)?.phone ?? second, undefined, slot(1))];
  j.later = await homeowner(j, canary(2)?.phone ?? later, undefined, slot(2));
  await j.control.setFaults({ twilio: "suspended" });
  for (const r of requests) j.retries.push(await firstQuote(j, r));
  await failFourTimes(j);
  // TXT-015: her refused first-quote text falls back to one email, to the request with her email only.
  if (run !== undefined && requests[0] !== undefined) run.homeowner(0, requests[0].contact, requests[0].job, [{ surface: "email", template: "text_failed", subjects: [] }]);
  const [withEmail, noEmail] = j.retries; if (withEmail === undefined || noEmail === undefined) throw new Error("no retry homeowners");
  await expect.poll(() => retryRow(withEmail), { timeout: 30_000 }).toBe("4|emailed");
  await expect.poll(() => retryRow(noEmail), { timeout: 30_000 }).toBe("4|call_back");
  for (const r of j.retries) expect(psql(`SELECT count(*) FROM messaging.portal_notice WHERE outbox_id = '${r.outbox}' AND recipient_id = '${r.contact}'`), "TXT-014: listed for her portal").toBe("1");
  expect(psql(`SELECT count(*) FROM ops.alert WHERE kind = 'messaging.call_back_due' AND subject_id = '${noEmail.outbox}'`), "TXT-015").toBe("1");
  expect(psql(`SELECT count(*) FROM ops.alert WHERE kind = 'messaging.call_back_due' AND subject_id = '${withEmail.outbox}'`)).toBe("0");
  await j.control.advanceClock(MINUTE); // messaging.email_due runs once a minute on the app clock
  await expect.poll(async () => (await j.control.sentEmails({ to: email })).filter((e) => e.text.includes(withEmail.body)).length, { timeout: 90_000 }).toBe(1);
  const emails = await j.control.sentEmails();
  expect(emails.filter((e) => e.text.includes(noEmail.body) || e.html.includes(noEmail.body)), "her link in no email").toEqual([]);
  expect((await j.control.sentTexts()).filter((m) => m.body === withEmail.body || m.body === noEmail.body), "nothing reached the carrier").toEqual([]);
  const delivered = emails.filter((e) => e.to.includes(email) && e.text.includes(withEmail.body));
  expect(delivered).toHaveLength(1);
  expect(delivered[0]?.to).toEqual([email]);
  expect(emails.filter((e) => e.text.includes(withEmail.body) || e.html.includes(withEmail.body))).toHaveLength(1);
  const path = /\/q\/[0-9a-f]+/.exec(delivered[0]?.text ?? "")?.[0];
  if (path === undefined) throw new Error("fallback email has no real quote link");
  await j.page.context().clearCookies();
  await j.page.goto(BASE + path);
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id = '${withEmail.job}'`);
  expect(number).toMatch(/^\d+$/);
  await expect(j.page.getByRole("heading", { level: 1 })).toHaveText(`Your quotes for request ${number}`);
  await expect(j.page.locator("#quote-1")).toContainText("Diagnostic visit, sample wording");
  expect((await j.control.setFaults({ twilio: null })).twilio ?? null).toBeNull();
  await run?.checkpoint("pre-release", [...requests, j.later].map((r) => r.job));
}
async function say(j: J4, words: string, label = "Your answer"): Promise<void> {
  await j.drive.type(j.page.getByLabel(label), words);
  await j.drive.press(j.page.getByRole("button", { name: "Send", exact: true }));
}
async function chat(j: J4, words: string): Promise<void> {
  await j.page.context().clearCookies();
  await j.page.goto(`${BASE}/request`);
  await say(j, words, "What job do you need done?");
}
/** TXT-024, INT-003: an emergency in the verified chat `webRequest` opened (the code step is done first, D-6789). */
async function safety(j: J4, words: string): Promise<void> {
  const [start, critical] = [Date.parse(await j.control.now()), Number(psql("SELECT count(*) FROM ops.alert WHERE severity = 'critical'"))];
  await say(j, words);
  await expect(j.page.locator("main ol")).toContainText(SAFETY_TEXT);
  expect(Date.parse(await j.control.now()) - start, "INT-003: within 5 minutes").toBeLessThanOrEqual(5 * MINUTE * 1000);
  await expect.poll(() => Number(psql("SELECT count(*) FROM ops.alert WHERE severity = 'critical'")), { timeout: 30_000 }).toBeGreaterThan(critical);
}
async function webRequest(j: J4, phone: string, words: string): Promise<void> {
  await chat(j, words);
  await j.drive.type(j.page.getByLabel("Your mobile number"), phone);
  await j.drive.press(j.page.getByRole("button", { name: "Text me a code" }));
  let code: string | undefined;
  await expect.poll(async () => {
    const reply = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(phone)}`);
    code = reply.ok ? ((await reply.json()) as { code?: string }).code : undefined;
    return code;
  }, { message: "the Verify stand-in's code (a keyboard press returns before the POST lands)" }).toMatch(/^\d+$/);
  await j.drive.type(j.page.getByLabel("The code we texted you"), code ?? "");
  await j.drive.press(j.page.getByRole("button", { name: "Check the code" }));
  await expect(j.page.locator("#chat-notice")).toContainText("we've got your request");
}
/**
 * A minute job may already have scheduled its successor while its batch is still running.
 * Require both a future run and no unfinished work through the clock jump.
 */
async function minuteSettled(kind: "messaging.send_due" | "payments.pause_watch", through: string, pick?: string): Promise<void> {
  const scope = pick === undefined ? "" : ` OR (kind IN ('payments.charge_check','payments.pay_timer') AND payload->>'pick'='${pick}')`;
  await expect.poll(() => psql(`SELECT
      count(*) FILTER (WHERE kind = '${kind}' AND run_at > '${through}') > 0
      AND count(*) FILTER (WHERE run_at <= '${through}') = 0
    FROM core.task WHERE (kind = '${kind}'${scope}) AND done_at IS NULL AND dead_at IS NULL`),
  { timeout: 30_000, message: `${kind} finished through ${through}` }).toBe("t");
}
export async function step2Suspension(j: J4): Promise<void> {
  await ownerHome(j.page, j.drive);
  j.textsAtSuspension = (await j.control.sentTexts()).length;
  await submit(j.page, j.drive, "Yes, record the suspension");
  expect(modeState()).toMatch(/\|suspended$/);
  if (j.later === undefined) throw new Error("missing later homeowner");
  const later = await firstQuote(j, j.later);
  await minuteSettled("messaging.send_due", await j.control.advanceClock(10 * MINUTE));
  expect(psql(`SELECT status || '|' || attempts FROM messaging.outbox WHERE id = '${later.outbox}'`)).toMatch(/^(queued|expired)\|0$/);
  expect(psql(`SELECT count(*) FROM messaging.text_retry WHERE outbox_id = '${later.outbox}'`)).toBe("0");
  expect((await j.control.sentTexts()).filter((m) => m.body === later.body)).toEqual([]);
  await webRequest(j, j.web.gas, "The kitchen faucet drips all night.");
  await safety(j, "I smell gas in the kitchen near the stove.");
  const gas = contactOf(j.web.gas);
  await expect.poll(() => psql(`SELECT count(*) FROM ops.alert WHERE kind = 'messaging.call_back_due' AND subject_kind = 'privacy.contact'
    AND subject_id = '${gas}' AND resolved_at IS NULL`), { timeout: 30_000, message: "TXT-023: the worker's paused_safety call-back before the digest (D-6873)" }).toBe("1");
  await j.page.goto(`${BASE}/`);
  await expect(j.page.getByRole("status").and(j.page.locator(".site-banner"))).toBeVisible();
  await ownerHome(j.page, j.drive);
  await j.page.goto(`${BASE}/owner/digest`);
  const open = Number(psql(`SELECT count(*) FROM ops.alert WHERE kind IN ${CALL_BACK_KINDS} AND resolved_at IS NULL`));
  expect(open, "TXT-023: the call list holds the run's call-backs").toBeGreaterThan(j.callBacks);
  await expect(j.page.locator("#digest-lines")).toContainText(`Call-backs due: ${String(open)}`);
  expect((await j.control.sentTexts()).filter((m) => m.body === later.body)).toEqual([]);
  await j.page.goto(`${BASE}/owner/home`);
  await expect.poll(() => psql("SELECT count(*) FROM messaging.outbox WHERE status = 'sending'"), { timeout: 30_000 }).toBe("0");
  j.queuedFrom = psql("SELECT coalesce(max(created_at), 'epoch')::text FROM messaging.outbox"); // read before the save, so no row queued at the switch counts as earlier
  j.textsAtSwitch = (await j.control.sentTexts()).length;
  await channel(j.page, j.drive, true);
  await expect(j.page.locator("#homeowner-texting")).toContainText("Texting to homeowners is off.");
  await noTextWhileSuspended(j);
}
/** TXT-022: while the line is suspended no number texts a homeowner: every carrier text since the suspension went to a business from a business number (Verify codes are the stand-in's separate log, D-5710). */
async function noTextWhileSuspended(j: J4): Promise<void> {
  const homeowners = new Set([...j.retries, ...(j.later === undefined ? [] : [j.later])].map((r) => r.fake.phone).concat(Object.values(j.web)));
  for (const t of (await j.control.sentTexts()).slice(j.textsAtSuspension)) {
    expect(t.from, `TXT-022: carrier text ${t.sid} from the suspended homeowner line`).not.toBe(HOMEOWNER_LINE);
    expect(homeowners.has(t.to) || contactOf(t.to) !== "", `TXT-022: carrier text ${t.sid} to a homeowner`).toBe(false);
  }
}
function attemptKey(pick: string, n: number): string {
  const mac = createHmac("sha256", keyedIdSecret());
  for (const part of ["payments.charge_attempt", `pick-${pick}-try${String(n)}`]) {
    const len = Buffer.alloc(8);
    len.writeBigUInt64BE(BigInt(Buffer.byteLength(part)));
    mac.update(len).update(part);
  }
  return mac.digest("hex");
}
async function confirmAttempts(page: Page, intent: string): Promise<{ idempotency_key_digest: string; outcome: string }[]> {
  const reply = await page.request.get(`${STAND_IN}/_stand_in/stripe/confirm_attempts?payment_intent=${intent}`);
  return ((await reply.json()) as { attempts: { idempotency_key_digest: string; outcome: string }[] }).attempts;
}
async function press(j: J4, seeded: Seeded, card: string, n: number): Promise<string> {
  const browser = j.page.context().browser(), context = await browser?.newContext();
  if (context === undefined) throw new Error("no browser");
  try {
    const page = await context.newPage();
    await openAsOwner(page, seeded, card);
    j.businessPages.push(await page.content());
    await sentinelPress(j, seeded, await page.content(), n);
    await j.drive.press(page.getByRole("button", { name: `Confirm and pay $${String(seeded.feeCents / 100)}` }));
    await expect.poll(() => psql(`SELECT status FROM payments.charge_attempt WHERE pick_id = '${seeded.pick}' AND try_no = ${String(n)}`), { timeout: 30_000 }).not.toBe("");
    return psql(`SELECT status FROM payments.charge_attempt WHERE pick_id = '${seeded.pick}' AND try_no = ${String(n)}`);
  } finally { await context.close(); }
}
const sha256 = (s: string): string => createHash("sha256").update(s).digest("hex");
const stripeDown = (pick: string): string =>
  psql(`SELECT extract(epoch FROM t.due_at - a.started_at)::bigint || '|' || (t.ended_at IS NOT NULL) FROM payments.pay_timer t
    JOIN payments.charge_attempt a ON a.pick_id = t.pick_id AND a.try_no = 2 WHERE t.pick_id = '${pick}' AND t.kind = 'stripe-down'`);
const intentEnded = (pick: string): string => psql(`SELECT ended_at IS NOT NULL FROM payments.pick_intent WHERE pick_id = '${pick}'`);
async function unreachableConfirm(j: J4, seeded: Seeded): Promise<string> {
  await press(j, seeded, "pm_card_chargeDeclined", 1);
  // The attempt is stored as `sent` before Stripe answers; the decline follows.
  await expect.poll(() => psql(`SELECT status FROM payments.charge_attempt WHERE pick_id = '${seeded.pick}' AND try_no = 1`),
    { message: "setup: the first press opens the intent", timeout: 30_000 }).toBe("declined");
  const intent = psql(`SELECT stripe_intent_id FROM payments.pick_intent WHERE pick_id = '${seeded.pick}'`);
  const armed = await j.page.request.post(`${STAND_IN}/_stand_in/stripe/confirm_fault`, { data: { payment_intent: intent, fault: "unavailable" } });
  expect(armed.status()).toBe(200);
  expect(await press(j, seeded, "pm_card_visa", 2), "a 503 is never a decline").toMatch(/^(sent|unreachable)$/);
  await j.control.setFaults({ stripe: "unavailable" });
  // The stand-in can record the 503 while the attempt is still sent. The server
  // commits its answer and the release timer together before we can inspect them.
  await expect.poll(() => stripeDown(seeded.pick), {
    message: "FEE-018: the outage timer was committed", timeout: 30_000,
  }).not.toBe("");
  const attempts = await confirmAttempts(j.page, intent);
  expect(attempts.map((a) => a.idempotency_key_digest), "FEE-016: one key per attempt").toEqual([1, 2].map((n) => sha256(attemptKey(seeded.pick, n))));
  expect(attempts[1]?.outcome).toBe("unavailable");
  expect(stripeDown(seeded.pick), "FEE-018: the release is due 4 hours on").toBe(`${String(4 * HOUR)}|false`);
  return intent;
}
async function fourHourRelease(j: J4, seeded: Seeded): Promise<void> {
  const due = Number(psql(`SELECT extract(epoch FROM due_at)::bigint FROM payments.pay_timer WHERE pick_id = '${seeded.pick}' AND kind = 'stripe-down'`));
  const beforeDue = await j.control.advanceClock(due - Math.floor(Date.parse(await j.control.now()) / 1000) - 30);
  await minuteSettled("payments.pause_watch", beforeDue, seeded.pick);
  expect(intentEnded(seeded.pick), "not ended before its due time").toBe("f");
  await j.control.advanceClock(60);
  await expect.poll(() => intentEnded(seeded.pick), { timeout: 90_000 }).toBe("t");
  await expect.poll(() => psql(`SELECT status FROM picks.pick WHERE id = '${seeded.pick}'`)).toBe("payment_failed");
  await expect.poll(() => psql(`SELECT status FROM jobs.job WHERE id = '${seeded.job}'`)).toBe("quotes_ready");
  await expect.poll(() => psql(`SELECT count(*) FROM core.task WHERE kind = 'jobs.homeowner_text' AND payload->>'job' = '${seeded.job}' AND payload->>'template' = 'pick_lapsed'`)).toBe("1");
  expect(psql(`SELECT count(*) FROM picks.release WHERE pick_id = '${seeded.pick}'`)).toBe("0");
}
async function chargeOf(page: Page, pick: string): Promise<{ amount: number; refunded: number }[]> {
  const reply = await page.request.get(`${STAND_IN}/stripe/v1/charges?created[gte]=0&limit=100`, { headers: STRIPE_AUTH });
  const listed = (await reply.json()) as { data: { metadata?: { pick_id?: string }; status: string; amount: number; amount_refunded?: number }[] };
  return listed.data.filter((c) => c.metadata?.pick_id === pick && c.status === "succeeded").map((c) => ({ amount: c.amount, refunded: c.amount_refunded ?? 0 }));
}
export async function step3Stripe(j: J4): Promise<void> {
  const run = sentinelRuns.get(j), at = await j.control.now();
  const seeded = run === undefined ? seedPick({ at }) : seedPick({ at, homeowner: seedContact(fixtureAt(run.options.fixtures, 3)) });
  if (run !== undefined) { run.homeowner(3, contactOfJob(seeded.job), seeded.job); run.business(seeded.business, seeded.job); }
  j.pick = seeded;
  // Legitimate alternative quote input (confirm_pay.spec.ts); not the expiry or next-offer output.
  const alternate = randomUUID(), quoteAt = await j.control.now();
  psql(`INSERT INTO quotes.quote (job_id, business_id, format, amount_cents, confirm_on_site, notes, original, ai_read, confirmed, received_at)
    VALUES ('${seeded.job}', '${alternate}', 'firm', 19000, false, '', 'Sample alternative quote', false, true, '${quoteAt}')`);
  const intent = await unreachableConfirm(j, seeded);
  await fourHourRelease(j, seeded);
  // PICK-046, FEE-018, D-7632: her released pick's one notice, by email.
  run?.homeowner(3, contactOfJob(seeded.job), seeded.job, [lapseNotice(seeded.job, seeded.pick)]);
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
export async function step4Ai(j: J4): Promise<void> {
  await j.control.setFaults({ ai: "529" });
  await webRequest(j, j.web.chat, "AC blowing warm air");
  await expect(j.page.locator("main form").locator("textarea, input:not([type=hidden])")).toHaveCount(1);
  const asked = j.page.locator("main ol .said-ours").last(); // INT-021: the fixed bank's questions, each at once
  await expect(asked).toContainText("What's the ZIP code where the work is?", { timeout: 5_000 });
  await expect(j.page.getByLabel("Your answer")).toHaveAccessibleDescription(/What.s the ZIP code/);
  await say(j, "86403");
  await expect(asked).toContainText("How soon do you need this?", { timeout: 5_000 });
  await expect(j.page.locator("main")).not.toContainText(/we have your message/i);
  await safety(j, "There are sparks coming from the electrical outlet.");
  await j.control.setFaults({ ai: null });
}
/**
 * TD-TXT-15 after the switch to web-and-email (D-5657, D-5714): no homeowner text row for anyone but a By-text
 * homeowner, one whose vault contact predates the switch (steps 1 and 2's, or an earlier journey's whose job moves on the
 * advanced clock, such as a who's-calling text that waited for her sending hours), never the run's web-chat homeowners; those rows
 * never reach the carrier, and once texting is back on each is expired unsent (D-2188).
 */
function noNewText(j: J4, recovered: boolean): void {
  expect(j.queuedFrom).not.toBe("");
  const web = Object.values(j.web).map(contactOf).filter((c) => c !== "").map((c) => `'${c}'`).concat("'00000000-0000-0000-0000-000000000000'").join(", ");
  const byText = `SELECT id FROM privacy.contact WHERE created_at <= '${j.queuedFrom}' AND id NOT IN (${web})`;
  expect(psql(`SELECT count(*) FROM (${byText}) b WHERE id IN (${[...j.retries, ...(j.later === undefined ? [] : [j.later])].map((r) => `'${r.contact}'`).join(", ")})`), "steps 1 and 2's homeowners were texted first").not.toBe("0");
  const after = `FROM messaging.outbox WHERE recipient_kind = 'homeowner' AND created_at > '${j.queuedFrom}'`;
  const named = psql(`SELECT string_agg(recipient_kind || ':' || recipient_id || ' ' || template_id || ' ' || status, ', ' ORDER BY created_at) ${after} AND recipient_id NOT IN (${byText})`);
  expect(named, "TD-TXT-15: no new homeowner's text (each row named: recipient, template, status)").toBe("");
  const held = psql(`SELECT count(*) ${after} AND (provider_sid IS NOT NULL OR status NOT IN (${recovered ? "'expired'" : "'queued', 'expired'"}))`);
  expect(held, "TD-TXT-15: no text queued after the switch is sent").toBe("0");
}
/** TD-TXT-15 at the fake carrier: each text since the switch is a pre-switch outbox row's, by its message key. */
async function carrierSinceSwitch(j: J4): Promise<void> {
  for (const { sid } of (await j.control.sentTexts()).slice(j.textsAtSwitch)) {
    const [key = "", early = ""] = psql(`SELECT idempotency_key || '|' || (created_at <= '${j.queuedFrom}')::text FROM messaging.outbox WHERE provider_sid = '${sid}'`).split("|");
    expect(early, `TD-TXT-15: carrier text ${sid} belongs to a row queued before the switch`).toBe("true");
    expect((await j.control.sentTexts({ key })).map((m) => m.sid)).toContain(sid);
  }
}
/**
 * Every worker-registered `core.task` kind whose handler can queue a homeowner text, directly or one or two tasks on (D-6830),
 * among them `quotes.count_update`, `payments.pick_ended`, `payments.pay_timer`, `picks.address_needed`,
 * `picks.fraud_warning`, `intake.cards_approved` and `intake.emergency_released`. The daily `jobs.timer_backstop`,
 * which re-queues itself, is left out.
 */
const HOMEOWNER_TEXT_TASKS = ["jobs.homeowner_text", "quotes.count_update", "jobs.timeout", "jobs.check_in", "quotes.windows_end",
  "payments.pick_ended", "payments.pay_timer", "picks.confirm_ends", "picks.payment_returned", "intake.no_reply", "intake.request_no_reply",
  "intake.card_timer", "intake.page_card_timer", "intake.cards_approved", "intake.emergency_released", "picks.address_needed",
  "intake.picture_text", "picks.unreachable_step", "picks.fraud_warning", "calls.whos_calling", "picks.held_success",
  "payments.held_release", "intake.address_in", "messaging.inbound_retry"];
/** Step 5 waits until no task of those kinds is due by the app clock, so none queues a text after texting is back on (D-5714). */
async function textTasksSettled(j: J4): Promise<void> {
  const [now, kinds] = [await j.control.now(), HOMEOWNER_TEXT_TASKS.map((k) => `'${k}'`).join(", ")];
  const due = (): string => psql(`SELECT coalesce(string_agg(kind || ' ' || id, ', ' ORDER BY id), '') FROM core.task
    WHERE kind IN (${kinds}) AND done_at IS NULL AND dead_at IS NULL AND run_at <= '${now}'`);
  await expect.poll(due, { message: "no due task that can text a homeowner (kind and id named)", timeout: 120_000 }).toBe("");
}
const unmatched = (): string => psql("SELECT count(*) FROM ops.alert WHERE kind IN ('payments.ledger_mismatch', 'payments.unknown_charge', 'payments.reconcile_charge_failed')");
const checkpoint = (): string => psql("SELECT coalesce(max(run_started_at)::text, '') FROM payments.reconcile_checkpoint");
export async function step5Recover(j: J4): Promise<void> {
  await j.control.clearFaults();
  await noTextWhileSuspended(j);
  await ownerHome(j.page, j.drive);
  await submit(j.page, j.drive, "Yes, it works again");
  expect(modeState()).toBe("false|web_and_email|restored");
  const [ran, alerts] = [checkpoint(), unmatched()];
  await j.control.advanceClock(25 * HOUR);
  await expect.poll(checkpoint, { timeout: 120_000 }).not.toBe(ran);
  expect(unmatched(), "FEE-029: nothing unmatched").toBe(alerts);
  expect(psql("SELECT count(*) FROM payments.reconcile_open WHERE settled_at IS NULL"), "FEE-029: the whole run").toBe("0");
  await textTasksSettled(j);
  noNewText(j, false);
  await texting(j.page, j.drive, true); // only switch_on makes a restored line working (D-6650)
  expect(modeState()).toBe("true|web_and_email|working");
  await j.control.advanceClock(MINUTE); // the minute senders run once on the working line
}
/** Opens one sealed `privacy.contact` column with the run's fake vault key (the positive vault fixture). */
function openVault(contact: string, column: string): string | undefined {
  const hex = psql(`SELECT encode(${column}, 'hex') FROM privacy.contact WHERE id = '${contact}'`);
  if (hex === "") return undefined;
  const bytes = Buffer.from(hex, "hex"), key = Buffer.from(keyedSecrets().vaultKey.split(":")[1] ?? "", "base64");
  expect(bytes.readUInt16BE(0)).toBe(1);
  const decipher = createDecipheriv("aes-256-gcm", key, bytes.subarray(2, 14));
  decipher.setAAD(Buffer.from(`privacy.contact|${column}|${contact}|v1`));
  decipher.setAuthTag(bytes.subarray(-16));
  return Buffer.concat([decipher.update(bytes.subarray(14, -16)), decipher.final()]).toString("utf8");
}
function vaultOf(r: RequestFixture): Sentinel {
  const email = openVault(r.contact, "email");
  return { name: openVault(r.contact, "name") ?? "", phone: openVault(r.contact, "phone") ?? "", address: openVault(r.contact, "address") ?? "", ...(email === undefined ? {} : { email }) };
}
// The logs carry no job IDs, so each log's positive control is this journey's own activity there:
// step 3's replayed late-success webhook (keyed web) and the outbox sender's runs (worker).
const [WEB_ACTIVITY, WORKER_ACTIVITY] = ["stripe event cleared nothing", '"kind":"messaging.send_due"'];
interface Surfaces { run: string; dump: string; emails: Awaited<ReturnType<Control["sentEmails"]>>; texts: Awaited<ReturnType<Control["sentTexts"]>> }
async function surfaces(j: J4): Promise<Surfaces> {
  const dump = spawnSync("pg_dump", ["--data-only", "--exclude-schema=privacy", process.env.DATABASE_URL ?? ""], { encoding: "utf8", maxBuffer: 512 * 1024 * 1024 });
  expect(dump.status, "pg_dump").toBe(0);
  return { run: j.logs.web.run, dump: dump.stdout, emails: (await j.control.sentEmails()).slice(j.emailsFrom), texts: (await j.control.sentTexts()).slice(j.textsFrom) };
}
function capture(run: string, surface: Capture["surface"], text: string, activity: string): Capture {
  expect(activity.length > 0 && text.includes(activity), `positive ${surface} activity`).toBe(true);
  return { surface, text, run, stage: "preRelease", start: 0, end: Buffer.byteLength(text), complete: true, observedActivity: true, authorizedRelease: false };
}
/** Every pre-release surface for one homeowner, positively observed (T955, D-6333 M04); her own texts and emails are left out. */
async function capturesFor(j: J4, s: Surfaces, own: Sentinel, job: string, positive: string): Promise<Capture[]> {
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id = '${job}'`);
  // The job's card email to the seeded business; no other email or text can satisfy this positive control.
  const delivered = s.emails.filter((e) => e.to.includes(j.businessMail) && number !== "" && e.text.includes(number)).map((e) => ({ ...e, sid: e.id }));
  expect(delivered.length, "actual business delivery; missing evidence is a plan gap").toBeGreaterThan(0);
  const businessText = JSON.stringify(delivered), sid = delivered[0]?.sid ?? "";
  const other = [...s.emails.filter((e) => !e.to.includes(own.email ?? "")).map((e) => JSON.stringify(e)), ...s.texts.filter((t) => t.to !== own.phone).map((t) => JSON.stringify(t))].join("\n");
  return [capture(s.run, "database", s.dump, positive), captureLog("keyed-web", j.logs.web, "preRelease", WEB_ACTIVITY), captureLog("worker", j.logs.worker, "preRelease", WORKER_ACTIVITY),
    capture(s.run, "jobCard", j.cards.join("\n") + j.businessPages.join("\n"), job), capture(s.run, "businessMessage", businessText, sid), capture(s.run, "businessMessage", businessText + other + await j.page.content(), sid)];
}
/** Each capture, with the sentinel phone planted in it alone, must fail the check: no assertion that cannot fail. */
function plantedFails(captures: Capture[], phone: string, check: (planted: Capture[]) => void): void {
  for (const [i, original] of captures.entries()) {
    const text = original.text + "\n" + phone;
    const planted = captures.map((c, n) => n === i ? { ...c, text, end: c.start + Buffer.byteLength(text) } : c);
    expect(() => { check(planted); }).toThrow(/sentinel leak/);
  }
}
/** TD-PRIV-02 for steps 1 and 2's text homeowners: the full T955 proof, notices read from her portal list or, for the paused one, her queued quote text. */
async function textHomeowner(j: J4, s: Surfaces, r: RequestFixture, notice: string): Promise<void> {
  const want: Expected = { outcome: "notReached", notices: [{ kind: "first_quote", recipient: r.contact }], provider: [], ledger: [], releases: [], audits: ["intake|open", "open|quotes_ready"].map((transition) => ({ action: "status_changed", subject: r.job, transition })) };
  const notices = JSON.parse(psql(`SELECT coalesce(json_agg(json_build_object('kind', template_id, 'recipient', recipient_id)), '[]') FROM messaging.outbox WHERE ${notice}`)) as Expected["notices"];
  const audits = JSON.parse(psql(`SELECT coalesce(json_agg(json_build_object('action', action, 'subject', subject_id, 'transition', from_status || '|' || to_status)), '[]') FROM ops.audit_log WHERE subject_id = '${r.job}' AND action = 'status_changed'`)) as Expected["audits"];
  for (const table of ["picks.pick", "payments.pick_intent", "payments.ledger_entry"]) expect(psql(`SELECT count(*) FROM ${table} WHERE job_id = '${r.job}'`)).toBe("0");
  const releases = psql(`SELECT business_id FROM picks.release WHERE pick_id IN (SELECT id FROM picks.pick WHERE job_id = '${r.job}')`).split("\n").filter(Boolean);
  const captures = await capturesFor(j, s, r.fake, r.job, r.job);
  const got = { ...want, run: s.run, vault: vaultOf(r), captures, notices, audits, releases };
  proveJourney(r.fake, s.run, want, got);
  plantedFails(captures, r.fake.phone, (planted) => { proveJourney(r.fake, s.run, want, { ...got, captures: planted }); });
}
/** The 10-, 11-digit and common separated forms of a fake E.164 number (her only vaulted detail in the web chat). */
function phoneLeak(phone: string, captures: Capture[]): void {
  const local = phone.slice(2), [a, p, e] = [local.slice(0, 3), local.slice(3, 6), local.slice(6)];
  const forms = [phone, local, `${a}-${p}-${e}`, `(${a}) ${p}-${e}`, `${a}.${p}.${e}`, `${a} ${p} ${e}`, Buffer.from(phone).toString("hex"), Buffer.from(phone).toString("base64")];
  for (const c of captures) if (forms.some((f) => c.text.includes(f))) throw new Error(`journey proof: sentinel leak on ${c.surface}`);
}
/** TD-PRIV-02 for steps 2 and 4's web-chat homeowners: the vault holds her number, and no surface carries it (D-5713). */
async function webHomeowner(j: J4, s: Surfaces, phone: string): Promise<void> {
  const contact = contactOf(phone);
  expect(contact, "a verified web-chat homeowner").toMatch(/^[0-9a-f-]{36}$/);
  expect(openVault(contact, "phone"), "positive vault fixture").toBe(phone);
  const captures = await capturesFor(j, s, { phone, name: "", address: "" }, j.retries[0]?.job ?? randomUUID(), contact);
  phoneLeak(phone, captures);
  plantedFails(captures, phone, (planted) => { phoneLeak(phone, planted); });
}
async function sentinels(j: J4): Promise<void> {
  const s = await surfaces(j);
  for (const r of j.retries) await textHomeowner(j, s, r, `id IN (SELECT outbox_id FROM messaging.portal_notice WHERE outbox_id = '${r.outbox}')`);
  if (j.later === undefined) throw new Error("missing later homeowner");
  await textHomeowner(j, s, j.later, `recipient_id = '${j.later.contact}' AND template_id = 'first_quote' AND '${j.later.job}'::uuid = ANY(subject_ids)`);
  for (const phone of Object.values(j.web)) await webHomeowner(j, s, phone);
}
/** OPS-017, as J1's closing check: every status change of the run has its audit row, compared one to one. */
function auditedMoves(j: J4, pick: Seeded): void {
  const moves = (table: string, where: string): string => psql(`SELECT coalesce(string_agg(from_status || '|' || to_status, ',' ORDER BY id), '') FROM ${table} WHERE ${where}`);
  const jobMoves = moves("jobs.status_history", `job_id = '${pick.job}'`);
  expect(jobMoves, "the stripe-down pick's payment wait and release (FEE-030)").toBe("awaiting_confirm|payment_pending,payment_pending|quotes_ready");
  expect(moves("ops.audit_log", `subject_kind = 'jobs.job' AND subject_id = '${pick.job}' AND action = 'status_changed'`), "one audit row per job status change").toBe(jobMoves);
  expect(psql(`SELECT status FROM picks.pick WHERE id = '${pick.pick}'`)).toBe("payment_failed");
  expect(psql(`SELECT count(*) FROM ops.audit_log WHERE id >= ${String(j.auditFrom)} AND subject_id = '${pick.pick}' AND action = 'payments.pick_ended'`), "the pick's end to payment_failed is audited once").toBe("1");
  const modes = psql(`SELECT count(*) FROM messaging.mode_state WHERE seq > ${String(j.modeFrom)}`);
  expect(Number(modes), "suspension, channel, restore, texting on").toBeGreaterThanOrEqual(4);
  expect(psql(`SELECT count(*) FROM ops.audit_log WHERE id >= ${String(j.auditFrom)} AND action = 'messaging.mode_changed'`), "one audit row per mode change").toBe(modes);
}
export async function closingChecks(j: J4): Promise<void> {
  await expect.poll(() => psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_kind = 'homeowner' AND created_at > '${j.queuedFrom}' AND status <> 'expired'`), { message: "the held rows expire unsent (D-5714)", timeout: 90_000 }).toBe("0");
  noNewText(j, true);
  await carrierSinceSwitch(j);
  expect(psql("SELECT count(*) FROM (SELECT provider_sid FROM messaging.outbox WHERE provider_sid IS NOT NULL GROUP BY provider_sid HAVING count(*) > 1) d")).toBe("0");
  const pick = j.pick; if (pick === undefined) throw new Error("no outage pick");
  const charges = await chargeOf(j.page, pick.pick);
  expect(charges.length, "no duplicate charge").toBe(1);
  const ledger = psql(`SELECT coalesce(sum(CASE kind WHEN 'charge' THEN amount_cents WHEN 'refund' THEN -abs(amount_cents) ELSE 0 END), 0)
    FROM payments.ledger_entry WHERE job_id = '${pick.job}'`);
  expect(Number(ledger)).toBe(charges.reduce((sum, c) => sum + c.amount - c.refunded, 0));
  auditedMoves(j, pick);
  await sentinels(j);
}

/** TD-PRIV-02 (T970): the sentinel run's inventory; absent, every step runs exactly as before. */
const sentinelRuns = new WeakMap<J4, Inventory>();
/** The texts `homeowner`'s eleven replies draw (one trade question per answer), then her card and request. */
const J4_INTAKE = ["consent", "zip_question", "how_soon", "coverage_count_one", ...Array<string>(5).fill("trade_question"), "photo_ask", "name_address", "card_link", "request_out"];
/** The stripe-down pick's Confirm page: its first press is the pre-release checkpoint, a later one a closing page. */
async function sentinelPress(j: J4, seeded: Seeded, content: string, n: number): Promise<void> {
  const run = sentinelRuns.get(j);
  run?.page("card", "business", seeded.business, seeded.job, content);
  if (n === 1) await run?.checkpoint("pre-release", [seeded.job]);
}
/** The J4 spec's outage steps with four fake fixtures, then the closing checkpoint after its closing checks. */
export async function runSentinelJourney(options: JourneyOptions): Promise<void> {
  const was = before();
  const j = await begin(options.page, options.control, MOUSE);
  const inventory = new Inventory(options);
  sentinelRuns.set(j, inventory);
  try {
    for (const step of [step1Retries, step2Suspension, step3Stripe, step4Ai, step5Recover, closingChecks]) await step(j);
    for (const phone of Object.values(j.web)) inventory.bystander(contactByPhone(phone), []);
    await inventory.checkpoint("closing");
  } finally {
    sentinelRuns.delete(j);
    await restore(options.browser, was);
  }
}
