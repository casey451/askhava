/// <reference types="node" />
// T222 J1, TD-BIZ-22/25, TD-PRIV-02; D-5836, D-5979, D-6158, D-6165. Fake data only.
import { randomBytes, randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { expect, type Page } from "@playwright/test";
import type { Control, SentEmail } from "./fixtures";
import { MOUSE, type Driver } from "./j3";
import { keyedUrl, psql, seal, blindIndex, serve, stripeCalls, stripeDelivery, WAITING } from "./keyed";
import { callsTo, closing, standInCharges, STAND_IN, standInCode } from "./j2";
import { keyedSecrets } from "./webserver";
import { TWILIO_SMS_PATH, twilioSignature } from "./twilio_signature";

const BASE = keyedUrl();
const ACCOUNT = `AC${"0".repeat(32)}`;
const TO = "+15005550006";
export interface Candidate { id: string; email: string; phone: string }
export interface Journey {
  page: Page; control: Control; from: string; name: string; address: string;
  conversation: string; contact: string; job: string; path: string; pick: string;
  businesses: Candidate[]; selected: Candidate | undefined; fee: number; seen: Set<string>;
}
interface Message { id: string; template: string; body: string | null; key: string }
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
  const records = JSON.parse(psql(`SELECT coalesce(json_agg(json_build_object('id',id,'template',template_id,'body',body,'key',idempotency_key) ORDER BY created_at), '[]') FROM messaging.outbox WHERE recipient_id='${j.contact}'`)) as Message[];
  return Promise.all(records.map(async (m) => {
    if (m.body !== null) return m;
    const sent = await j.control.sentTexts({ key: m.key });
    expect(sent.length, "exact carrier MessageKey").toBe(1);
    return { ...m, body: sent[0]?.body ?? "" };
  }));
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
  if (!path) throw new Error("PLAN GAP: expected served link missing from delivered notice");
  return path.replaceAll("&amp;", "&");
}
/** Resolve the actual conversation by the first signed inbound SID. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function start(j: Journey, body: string, _drive: Driver = MOUSE): Promise<void> {
  await daytime(j.control);
  const sid = await text(j, body);
  await text(j, body, sid);
  const row = psql(`SELECT c.id || '|' || h.contact_id FROM intake.conversation c JOIN intake.homeowner h ON h.id=c.homeowner_id JOIN messaging.inbox i ON i.id=c.first_inbox_id WHERE i.message_sid='${sid}'`);
  [j.conversation, j.contact] = row.split("|") as [string, string];
  expect(Boolean(j.conversation && j.contact)).toBe(true);
  const got = await messages(j);
  expect(got.map((m) => m.template).sort()).toEqual(["consent", "zip_question"]);
  expect(got.find((m) => m.template === "consent")?.body).not.toMatch(/Reply (OK|YES)/i);
  expect(psql(`SELECT channel FROM intake.consent_record WHERE conversation_id='${j.conversation}'`)).toBe("sms");
  expect(psql(`SELECT count(*) FROM intake.emergency_event WHERE conversation_id='${j.conversation}'`)).toBe("0");
  got.forEach((m) => j.seen.add(m.id));
  expect(psql(`SELECT count(*) FROM messaging.inbox WHERE message_sid='${sid}'`), "one inbox row for a replayed SID").toBe("1");
  // D-6333 M03: tests/e2e/webserver.ts sets no ASKHAVA_HOMEOWNER_NUMBER, so the sender never claims
  // homeowner rows and delivery order is unobservable here: that vector alone is narrowed to T961.
}
/** Reads the request's actual job, after ZIP/area selection. */
export function jobOf(j: Journey): string {
  const id = psql(`SELECT job_id FROM intake.conversation WHERE id='${j.conversation}'`);
  expect(id).toMatch(/^[0-9a-f-]{36}$/);
  return id;
}
/** The fixture ROC numbers (tests/fixtures/license_source/roc) of the five T222 businesses, in seed order. */
export const LICENSES = ["ROC222391", "ROC222392", "ROC222393", "ROC222394", "ROC222395"];
/** D-6333 M01: the full R-39R subclass the importer stores unshortened (128-character bound, T957). */
export const FULL_R39R = "R-39R Air Conditioning and Refrigeration";
/** The latest ROC list day when the real importer recorded the fixture's R-39R row on it, else "". */
function importedDay(): string {
  return psql(`SELECT a.list_date FROM licensing.agency_record a WHERE a.license_number='${LICENSES[1] ?? ""}'
    AND a.list_date=(SELECT max(list_date) FROM licensing.list_import WHERE source='roc')`);
}
/** LIC-007, D-6693: the worker's own daily ROC run imports the fixture file; the clock only moves forward to its slot. */
export async function importRoc(control: Control): Promise<string> {
  for (let n = 0; n < 4 && importedDay() === ""; n += 1) {
    const due = psql(`SELECT id || '|' || run_at FROM core.task WHERE kind='licensing.daily_lists' AND dedupe_key LIKE 'licensing.daily_lists.roc.%' AND done_at IS NULL AND dead_at IS NULL ORDER BY run_at LIMIT 1`);
    const [task = "", runAt = ""] = due.split("|");
    expect(task, "a queued daily ROC run").not.toBe("");
    const wait = Math.ceil((Date.parse(runAt) - Date.parse(await control.now())) / 1000);
    if (wait > 0) await control.advanceClock(wait + 1);
    await expect.poll(() => psql(`SELECT done_at IS NOT NULL OR dead_at IS NOT NULL FROM core.task WHERE id=${task}`), { timeout: 60_000 }).toBe("t");
  }
  const day = importedDay();
  expect(day, "the importer recorded the fixture list as the latest").not.toBe("");
  const classes = psql(`SELECT string_agg(license_number || '=' || upper(class_code), ',' ORDER BY license_number) FROM licensing.agency_record WHERE list_date='${day}' AND license_number LIKE 'ROC22239_'`);
  expect(classes).toBe(LICENSES.map((l, i) => `${l}=${(i === 1 ? FULL_R39R : "R-39").toUpperCase()}`).join(","));
  return day;
}
/** T222 eligible and ineligible fixture businesses, including sealed mailbox and phone, bound to the imported licences. */
export async function seedHvac(j: Journey): Promise<void> {
  const day = await importRoc(j.control);
  const at = await j.control.now();
  const choices = ["AC not cooling", "AC not cooling", "furnace repair", "AC not cooling", "AC not cooling"];
  psql(`UPDATE businesses.business SET status='removed', pause_reason=NULL, status_changed_at=now() WHERE status <> 'removed' AND id IN (SELECT business_id FROM businesses.business_name WHERE business_name LIKE 'Sample E2E Cooling %')`);
  for (const [i, choice] of choices.entries()) seedCandidate(j, i, choice, { at, day });
}
/** Removes exactly this journey's fixture businesses (by their IDs), so a repeat run starts clean. */
export function dropHvac(j: Journey): void {
  if (j.businesses.length === 0) return;
  const ids = j.businesses.map((b) => `'${b.id}'`).join(",");
  psql(`UPDATE businesses.business SET status='removed', pause_reason=NULL, status_changed_at=now() WHERE id IN (${ids})`);
}
/** Initial business fixtures only; no quote, pick, release, or authorization seeded. */
function seedCandidate(j: Journey, i: number, choice: string, when: { at: string; day: string }): void {
  const { at, day } = when;
  const id = randomUUID(), mailbox = randomUUID(), line = randomUUID(), member = randomUUID();
  const email = `cooling-${String(i)}-${randomBytes(4).toString("hex")}@example.invalid`, phone = `+1928555018${String(i)}`;
  const license = LICENSES[i] ?? "";
  const bytes = (table: string, column: string, key: string, value: string): string => `decode('${seal(table, column, key, value).toString("hex")}','hex')`;
  psql(`WITH b AS (INSERT INTO businesses.business (id,status,pause_reason,created_at,status_changed_at) VALUES ('${id}',${i === 3 ? "'paused','self'" : "'active',NULL"},'${at}','${at}') RETURNING id),
    m AS (INSERT INTO businesses.team_member (id,business_id,mailbox_id,is_owner,cards_and_quotes,confirm_and_billing,added_at) SELECT '${member}',id,'${mailbox}',true,true,true,now() FROM b),
    v AS (INSERT INTO privacy.business_mailbox (id,address) VALUES ('${mailbox}',${bytes("privacy.business_mailbox","address",mailbox,email)})),
    ix AS (INSERT INTO privacy.business_mailbox_index (purpose,key_version,digest,mailbox_id) VALUES ('email',1,decode('${blindIndex("email",`business|${email}`).toString("hex")}','hex'),'${mailbox}')),
    w AS (INSERT INTO businesses.welcome (business_id,requested_at,sent_at) SELECT id,'${at}','${at}' FROM b),
    nm AS (INSERT INTO businesses.business_name (business_id,business_name,changed_at) SELECT id,'Example Cooling ${String(i)}','${at}' FROM b),
    t AS (INSERT INTO businesses.town (business_id,town) SELECT id,'${i === 4 ? "kingman" : "lake_havasu_city"}' FROM b),
    c AS (INSERT INTO businesses.job_type_choice (business_id,category,job_type) SELECT id,'hvac_repair','${choice}' FROM b),
    rl AS (INSERT INTO businesses.review_link (business_id,google_url,yelp_url,changed_at) SELECT id,'https://g.page/laftly-fixture-open','https://www.yelp.com/biz/laftly-fixture-open','${at}' FROM b),
    lc AS (INSERT INTO licensing.license_check (business_id,source,license_number,list_date,status,checked_at) SELECT id,'roc','${license}','${day}','active','${at}' FROM b)
    SELECT id FROM b`);
  // Separate writes keep FK order explicit; these are initial contact fixtures only.
  psql(`WITH p AS (INSERT INTO businesses.staff_phone (id,business_id,linked_by,linked_at) VALUES ('${line}','${id}','${member}',now()) RETURNING id),
    v AS (INSERT INTO privacy.staff_phone (line_id,number) SELECT id,${bytes("privacy.staff_phone","number",line,phone)} FROM p)
    INSERT INTO businesses.esign_consent (business_id,member_id,channel,wording_version,consented_at,line_id) SELECT '${id}','${member}','text','con019-v1',now(),id FROM p`);
  j.businesses.push({ id, email, phone });
  psql(`INSERT INTO businesses.mailbox_check (business_id,mailbox_id,open,sent_at,window_at,verified_at) VALUES ('${id}','${mailbox}',false,'${at}','${at}','${at}')`);
}
/** INT-016/017, D-6158: ZIP precedes urgency and the stored category/type is pinned. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function step2Zip(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  const got = await say(j, "86403", ["coverage_count_many", "how_soon"]);
  expect(got.find((m) => m.template === "coverage_count_many")?.body).toMatch(/send this to the 2 /);
  j.job = jobOf(j);
  expect(psql(`SELECT string_agg(question_id || '=' || choice, ',' ORDER BY question_id) FROM intake.intake_answer WHERE conversation_id='${j.conversation}' AND question_id IN ('trade_reading','job_type.hvac_repair')`)).toBe("job_type.hvac_repair=ac_not_cooling,trade_reading=hvac_repair");
}
/** INT-030/039/044: fixed HVAC question order and actual signed photo delivery. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function step3Questions(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  const questions = [/What kind of system/, /What's happening/, /About how old/, /error code or flashing light/, /Anything else/];
  for (const [i, answer] of ["2", "1", "1", "1", "2"].entries()) {
    const got = await say(j, answer, ["trade_question"]);
    expect(got[0]?.body).toMatch(questions[i] ?? /^$/);
  }
  const ask = await say(j, "Nothing else", ["photo_ask"]);
  expect(ask[0]?.body).toContain("A photo or two");
  const media = await picture(j);
  const shown = await notice(j, "photo_check");
  // INT-044: copied off the texting provider and deleted there once stored.
  await expect.poll(() => mediaStatus(media), { timeout: 30_000 }).toBe(404);
  expect(shown.body).toContain("Reply YES");
  const image = pathFrom(shown.body ?? "", /\/photos\/[a-zA-Z0-9_-]+/);
  const response = await j.page.request.get(BASE + image);
  expect(response.status()).toBe(200);
  expect(response.headers()["content-type"]).toContain("image/jpeg");
  expect(response.headers()["cache-control"]).toContain("no-store");
  await say(j, "YES", ["name_address"]);
  expect(psql(`SELECT count(*) FROM intake.intake_answer WHERE conversation_id='${j.conversation}' AND question_id='photo_ok'`)).toBe("1");
  expect(psql(`SELECT count(*) FROM privacy.photo WHERE job_id='${j.job}'`)).toBe("1");
}
/** T915's picture fixture; its SIDs restart with each stand-in process, so one this database already holds is skipped (repeat runs). */
async function pictureText(j: Journey): Promise<{ params: Record<string, string>; signature: string }> {
  for (let n = 0; n < 200; n += 1) {
    const response = await fetch(`${STAND_IN}/_stand_in/twilio/inbound`, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify({ from: j.from, to: TO, body: "", picture_fixture: true, media: ["image/png"], url: keyedSecrets().publicBaseUrl + TWILIO_SMS_PATH }) });
    expect(response.status).toBe(200);
    const result = await response.json() as { params: Record<string, string>; signature: string };
    if (psql(`SELECT count(*) FROM messaging.inbox WHERE message_sid='${result.params.MessageSid ?? ""}'`) === "0") return result;
  }
  throw new Error("no fresh picture-text SID");
}
/** T915 prerequisite: returned canonical params are sent unchanged; returns the provider media path. */
async function picture(j: Journey): Promise<string> {
  const result = await pictureText(j);
  const media = result.params.MediaUrl0 ?? "";
  expect(media.startsWith("https://api.twilio.com/")).toBe(true);
  expect(await mediaStatus(media), "the picture is on the provider before it is stored").toBe(200);
  // D-6713: the stand-in signs with its own fixed token, which the keyed binary's per-run token can
  // never verify; the returned fields go unchanged under the run's signature (every inbound text's signer).
  expect(result.signature).not.toBe("");
  expect((await postForm(TWILIO_SMS_PATH, result.params)).status).toBe(200);
  return media;
}
/** The provider's Media resource status for a picture-text media URL (INT-044: 404 once deleted there). */
async function mediaStatus(media: string): Promise<number> {
  const basic = Buffer.from(`${ACCOUNT}:fake`).toString("base64");
  const reply = await fetch(`${STAND_IN}/twilio${new URL(media).pathname}.json`, { headers: { authorization: `Basic ${basic}` } });
  return reply.status;
}
/** INT-027/041, CARD-001/013: real summary then SEND, exact eligible card set. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function step4Card(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  await text(j, `${j.name}, ${j.address}`);
  // INT-041: a card that fits in 2 segments is shown by text itself (no link), never with a contact detail.
  const card = await notice(j, "card_shown");
  expect(card.body).toMatch(/Here's request \d+ as businesses will see it: .+ It goes out in 30 minutes\. Reply EDIT to change it, or SEND to send it now\.$/s);
  for (const detail of [j.name, j.address, j.from]) expect((card.body ?? "").includes(detail)).toBe(false);
  expect(psql(`SELECT count(*) FROM quotes.job_card WHERE job_id='${j.job}'`)).toBe("0");
  await text(j, "SEND");
  const ids = j.businesses.slice(0, 2).map((b) => b.id).sort();
  await expect.poll(() => psql(`SELECT business_id FROM quotes.job_card WHERE job_id='${j.job}' ORDER BY business_id`), { timeout: 30_000 }).toBe(ids.join("\n"));
  await notice(j, "request_out");
  expect(psql(`SELECT count(*) FROM privacy.contact WHERE id='${j.contact}' AND name IS NOT NULL AND address IS NOT NULL`)).toBe("1");
}
/** Find a delivered email, not a manufactured action token. */
export async function mail(j: Journey, email: string, matches: (m: SentEmail) => boolean): Promise<SentEmail> {
  // The queued-email drain runs once a minute of the app clock (messaging::email_due DUE_EVERY).
  await expect.poll(async () => (await j.control.sentEmails({ to: email })).filter(matches).length, { timeout: 90_000 }).toBeGreaterThan(0);
  const result = (await j.control.sentEmails({ to: email })).filter(matches).at(-1);
  if (!result) throw new Error("expected email absent");
  return result;
}
/** Sign in via a delivered card's notice link and the subsequent delivered sign-in email. */
export async function openBusiness(j: Journey, b: Candidate, m: SentEmail, drive: Driver = MOUSE): Promise<void> {
  await j.page.context().clearCookies();
  const link = pathFrom(m.text + " " + m.html, /\/b\/(?:jobs\/\d+|sign-in\?[^\s"<>]+|a\/[a-z_-]+\/[a-z0-9/-]+)/);
  await j.page.goto(BASE + link);
  const p = j.page;
  if (await p.getByRole("button", { name: "Sign in", exact: true }).isVisible()) {
    await drive.press(p.getByRole("button", { name: "Sign in", exact: true }));
  } else if (!(await p.getByRole("heading", { name: "Job card" }).isVisible())) {
    await p.goto(BASE + "/b/sign-in");
    await drive.type(p.locator("#email"), b.email);
    await drive.press(p.getByRole("button", { name: "Email me a sign-in link" }));
  } else { return; }
  const sign = await mail(j, b.email, (e) => /\/b\/sign-in\/[a-zA-Z0-9_-]+/.test(e.text + e.html));
  await p.goto(BASE + pathFrom(sign.text + sign.html, /\/b\/sign-in\/[a-zA-Z0-9_-]+(?:\?job=\d+)?/));
  await drive.press(p.getByRole("button", { name: "Sign in", exact: true }));
  const codeField = p.getByLabel("Sign-in code");
  if (await codeField.isVisible()) {
    const phoneCode = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(b.phone)}`);
    const sentCode = (await phoneCode.json() as { code?: string }).code;
    let code = sentCode;
    if (!code) {
      const codeMail = await mail(j, b.email, (e) => /sign.in code/i.test(e.subject));
      code = /\b\d{6}\b/.exec(codeMail.text)?.[0];
    }
    if (!code) throw new Error("PLAN GAP: delivered sign-in code missing (business_signin.rs:314)");
    await drive.type(codeField, code);
    await drive.press(p.getByRole("button", { name: "Sign in", exact: true }));
  }
  if (/\/b\/jobs\/\d+/.test(link)) await p.goto(BASE + link);
  await expect(p.getByRole("heading", { name: "Job card" })).toBeVisible();
}
/** A served Quote action link (BIZ-038), as the open-cards email carries it. */
const QUOTE_LINK = /\/b\/a\/quote\/[0-9a-f-]+\/[0-9a-f]+/;
/** CARD-022: moves the app clock forward to just past the next 5 p.m. Arizona hour, a person's default open-cards email time. */
export async function digestSlot(control: Control): Promise<void> {
  const hour = 3_600_000, arizona = Date.parse(await control.now()) - 7 * hour;
  const day = arizona - (arizona % (24 * hour));
  const next = [17, 41].map((h) => day + h * hour).find((t) => t > arizona) ?? arizona;
  await control.advanceClock(Math.ceil((next - arizona) / 1000) + 60);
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
  await drive.press(p.getByRole("button", { name: /^Send quote for job \d+$/ }));
}
/** Both diagnostic quotes through real card emails, no minted tokens. */
export async function step5Quotes(j: Journey, drive: Driver = MOUSE): Promise<void> {
  const quoters = j.businesses.slice(0, 2);
  for (const b of quoters) {
    const m = await mail(j, b.email, (e) => /Quote by/i.test(e.subject + e.text));
    await openBusiness(j, b, m, drive);
    await expect(j.page.locator("#job-photos img")).toHaveCount(1);
  }
  await digestSlot(j.control);
  for (const [i, b] of quoters.entries()) {
    const digest = await mail(j, b.email, (e) => QUOTE_LINK.test(e.text + e.html));
    await j.page.context().clearCookies();
    await j.page.goto(BASE + pathFrom(digest.text + " " + digest.html, QUOTE_LINK));
    await fillQuote(j, true, `Diagnostic visit, example ${String(i + 1)}`, drive);
    expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("1");
    if (i === 0) {
      const first = await notice(j, "first_quote");
      expect(first.body).toContain("Free for you.");
      expect(first.body).toContain("Reply LIST");
      j.path = pathFrom(first.body ?? "", /\/q\/[0-9a-f]+/);
    }
  }
  const all = await notice(j, "quote_update");
  j.path = pathFrom(all.body ?? "", /\/q\/[0-9a-f]+/);
  await j.page.context().clearCookies();
  await j.page.goto(BASE + j.path);
  await expect(j.page.locator("#quotes > li h2")).toHaveText(["Quote #1", "Quote #2"]);
  await expect(j.page.locator("main")).toContainText("Every eligible quote shown, in the order received.");
  await expect(j.page.locator("#quote-status")).toHaveAttribute("role", "status");
  for (const i of [1, 2]) {
    const q = j.page.locator(`#quote-${String(i)}`);
    await expect(q).toContainText(`Diagnostic visit, example ${String(i)}`);
    // PICK-041: the licence number with its record line (LIC-026), the quoter's own fixture ROC number.
    await expect(q).toContainText(`ROC #${LICENSES[i - 1] ?? ""} showed Active on the ROC website`);
    await expect(q.getByRole("link", { name: /Google/i })).toBeVisible();
    await expect(q.getByRole("link", { name: /Yelp/i })).toBeVisible();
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
  await drive.choose(p.getByLabel(/^A phone call/));
  const codeReply = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(j.from)}`);
  const code = (await codeReply.json() as { code: string }).code;
  expect(code).toMatch(/^\d{6}$/);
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
  j.selected = j.businesses[n - 1];
  expect(psql(`SELECT business_id FROM picks.pick WHERE id='${j.pick}'`)).toBe(j.selected?.id);
}
/** Pick #2 is the J1 choice; T851 reuses pickQuote for its firm quote. */
export async function step6Pick(j: Journey, drive: Driver = MOUSE): Promise<void> { await pickQuote(j, 2, drive); }
/** Paid confirm from actual notice, no authorization fixture. */
export async function pay(j: Journey, drive: Driver = MOUSE): Promise<void> {
  const b = j.selected;
  if (!b) throw new Error("no chosen business");
  const p = j.page;
  const m = await mail(j, b.email, (e) => /Accept by/i.test(e.text + e.subject));
  expect(m.text + m.html).toContain("Can't take it");
  await p.context().clearCookies();
  await serve(p, "pm_card_visa");
  // D-6333 M02: the Confirm link the pick email delivered (T994, server::pick_email), never a minted one.
  const link = pathFrom(m.text + " " + m.html, /\/b\/a\/confirm\/[a-z0-9/-]+/);
  await p.goto(BASE + link);
  await drive.press(p.getByRole("button", { name: /^Confirm/ }));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText("Type your code to see the job");
  const code = standInCode(b.phone);
  await drive.type(p.getByLabel("6-digit code"), code);
  await drive.press(p.getByRole("button", { name: "Continue" }));
  await expect(p.getByRole("heading", { level: 2, name: "Before you confirm" })).toBeVisible();
  j.fee = Number(psql(`SELECT amount_cents FROM payments.pick_fee WHERE pick_id='${j.pick}'`));
  expect(j.fee).toBeGreaterThan(0);
  await expect(p.locator("#fee-line")).toContainText(`$${String(j.fee / 100)}`);
  await expect(p.getByRole("link", { name: "Go back" })).toBeVisible();
  await expect.poll(() => stripeCalls(p)).toEqual(["init test key", "mount #card-element"]);
  await drive.choose(p.locator("#save-card"));
  await drive.press(p.getByRole("button", { name: `Confirm and pay $${String(j.fee / 100)}` }));
  await expect(p.locator("#confirm-status")).toHaveText(WAITING);
  expect(closing(b.id, j.pick, j.job).releases).toBe(0);
  await replayPayment(j);
  await expect.poll(() => closing(b.id, j.pick, j.job).releases, { timeout: 30_000 }).toBe(1);
  expect(closing(b.id, j.pick, j.job).basis).toBe("paid");
  expect(psql(`SELECT count(*) FROM payments.card_authorization WHERE business_id='${b.id}'`)).toBe("1");
  await p.goto(`${BASE}/b/picks/${j.pick}`);
  await expect(p.locator("main")).toContainText(j.name);
  await expect(p.locator("main")).toContainText(j.address);
  expect((await p.locator("main").innerText()).includes(j.from)).toBe(false);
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
  for (let i = 0; i < 2; i += 1) expect((await j.page.request.post(BASE + "/webhooks/stripe", { headers, data: payload })).status()).toBe(200);
}
/** Real person-placed inbound voice, followed by signed final dialed leg. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function maskedCall(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  if (!j.selected) throw new Error("no selected business");
  const number = psql(`SELECT pool_number FROM calls.number_pool WHERE job_id='${j.job}' AND closed_at IS NULL`);
  expect(number.length).toBeGreaterThan(0);
  const parent = `CA${randomBytes(16).toString("hex")}`, leg = `CA${randomBytes(16).toString("hex")}`;
  const form = { CallSid: parent, From: j.selected.phone, To: number };
  const reply = await postForm("/webhooks/twilio/voice", form);
  expect(reply.status).toBe(200);
  const xml = await reply.text();
  // BLOCKED: if a shared pool PIN/confirmation is required, drive the emitted Gather action first (inbound_voice.rs:241-247).
  expect(xml.includes("<Dial")).toBe(true);
  const final = await postForm("/webhooks/twilio/voice/dialed-status", { CallSid: leg, ParentCallSid: parent, CallStatus: "completed", CallDuration: "50", AnsweredBy: "human" });
  expect(final.status).toBe(200);
  expect(psql(`SELECT caller || '|' || answered_by || '|' || length_seconds FROM calls.call_log WHERE call_sid='${leg}'`)).toBe("business|person|50");
}
/** Day-three worker task, real DONE and idempotent second DONE. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function dayThree(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  const due = psql(`SELECT run_at FROM core.task WHERE payload->>'job'='${j.job}' AND payload->>'template'='check_in_day3' ORDER BY run_at LIMIT 1`);
  expect(due.length).toBeGreaterThan(0);
  const seconds = Math.ceil((Date.parse(due) - Date.parse(await j.control.now())) / 1000);
  expect(seconds).toBeGreaterThanOrEqual(0);
  await j.control.advanceClock(seconds + 1);
  await daytime(j.control);
  await notice(j, "check_in_day3");
  await text(j, "DONE");
  await expect.poll(() => psql(`SELECT status FROM jobs.job WHERE id='${j.job}'`)).toBe("done");
  await notice(j, "feedback_request");
  await text(j, "DONE");
  expect((await messages(j)).filter((m) => m.template === "feedback_request").length).toBe(1);
  const other = j.businesses[0];
  if (!other) throw new Error("no other quoter");
  await mail(j, other.email, (e) => /went to another business this time/i.test(e.text));
  expect((await j.control.sentEmails({ to: other.email })).filter((e) => /went to another business this time/i.test(e.text)).length).toBe(1);
}
/** Four positive-first closing invariants; contact values never printed in assertion labels. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function closingChecks(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  if (!j.selected) throw new Error("no selected business");
  const m = await messages(j);
  expect(m.length).toBeGreaterThan(0);
  expect(new Set(m.map((x) => x.key)).size).toBe(m.length);
  expect(psql(`SELECT count(*) FROM (SELECT template_id,recipient_id,subject_ids FROM messaging.outbox WHERE recipient_id='${j.contact}' GROUP BY 1,2,3 HAVING count(*)>1) d`)).toBe("0");
  expect(await standInCharges(j.page.request, j.pick)).toEqual([j.fee]);
  const close = closing(j.selected.id, j.pick, j.job);
  expect(close.charges).toBe(1);
  expect(close.ledger).toBe(`charge:${String(j.fee)}`);
  const moves = psql(`SELECT from_status || '|' || to_status FROM jobs.status_history WHERE job_id='${j.job}' ORDER BY id`);
  expect(moves).toContain("intake|open");
  expect(moves).toContain("awaiting_confirm|connected");
  expect(psql(`SELECT from_status || '|' || to_status FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND action='status_changed' ORDER BY id`)).toBe(moves);
  expect(psql(`SELECT count(*) FROM privacy.contact WHERE id='${j.contact}' AND name IS NOT NULL AND address IS NOT NULL`)).toBe("1");
  const dump = spawnSync("pg_dump", [process.env.DATABASE_URL ?? "", "--data-only"], { encoding: "utf8", maxBuffer: 1 << 28 });
  expect(dump.status).toBe(0);
  for (const sentinel of [j.from, j.from.slice(2), j.address]) expect(dump.stdout.includes(sentinel), "sentinel outside vault").toBe(false);
  expect(await callsTo(j.page.request, j.businesses.map((b) => b.phone))).toEqual([]);
  // BLOCKED: web/worker log access not exposed in existing harness (J1 header); DB dump alone does not prove log absence.
}
