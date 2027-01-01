/// <reference types="node" />
// T222 J1, TD-BIZ-22/25, TD-PRIV-02; D-5836, D-5979, D-6158, D-6165. Fake data only.
import { createDecipheriv, createHash, randomBytes, randomUUID } from "node:crypto";
import { spawn, spawnSync } from "node:child_process";
import { createInterface } from "node:readline";
import { expect, type Page, type Locator } from "@playwright/test";
import type { Control, SentEmail } from "./fixtures";
import { settleQuoteUpdate } from "./quote_update";
import { MOUSE, type Driver } from "./j3";
import { captureLog, logBoundary, proveJourney, allProviderRows } from "./journey_proof";
import type { Capture, Expected, Observed, Sentinel, Stage, Surface } from "./journey_proof";
export { MOUSE, type Driver };
import { keyedUrl, psql, seal, blindIndex, serve, stripeCalls, stripeDelivery, WAITING } from "./keyed";
import { callsTo, closing, standInCharges, STAND_IN, standInCode } from "./j2";
import { keyedSecrets } from "./webserver";
import { fixtureAt, type JourneyOptions } from "./sentinel_helpers";
import { cardNotice, Inventory, textsAbout, type Declared } from "./sentinel_inventory";
import { TWILIO_SMS_PATH, twilioSignature } from "./twilio_signature";

/** Tab/arrow navigation only; native editing is permitted by M07/Q4. */
async function keyboardFocus(target: Locator, radio = false): Promise<void> {
  const page = target.page();
  for (let n = 0; n < 80; n++) {
    if (await target.evaluate((el) => el === document.activeElement)) return;
    if (radio && await target.evaluate((el) => {
      const active = document.activeElement;
      return el instanceof HTMLInputElement && active instanceof HTMLInputElement
        && el.type === "radio" && active.type === "radio" && el.name === active.name && el.form === active.form;
    })) {
      for (let i = 0; i < 20; i++) {
        await page.keyboard.press("ArrowRight");
        if (await target.evaluate((el) => el === document.activeElement)) return;
      }
      throw new Error("keyboard radio target not reached");
    }
    await page.keyboard.press("Tab");
  }
  throw new Error("keyboard target not reached");
}
export const KEYBOARD: Driver = {
  // Enter on the Tab-reached, asserted-focused target; `locator.press` waits for a navigation it starts, as a click does.
  async press(target) { await keyboardFocus(target); await expect(target).toBeFocused(); await target.press("Enter"); },
  async choose(target) {
    await keyboardFocus(target, true); await expect(target).toBeFocused();
    if (!(await target.isChecked())) await target.page().keyboard.press("Space");
    await expect(target).toBeChecked(); await expect(target).toBeFocused();
  },
  async type(target, value) {
    await keyboardFocus(target); await expect(target).toBeFocused();
    const keys = target.page().keyboard;
    if (await target.getAttribute("type") === "date") {
      const [year = "", month = "", day = ""] = value.split("-");
      await keys.press("ArrowLeft"); await keys.press("ArrowLeft");
      await keys.type(month + day + year);
    } else { await keys.press("Control+a"); await keys.press("Backspace"); await keys.type(value); }
    await expect(target).toHaveValue(value); await expect(target).toBeFocused();
  },
};
/** Explicit homeowner locale vectors; business pages remain the business's own locale. */
export interface Locale {
  consent: RegExp; noConfirmation: RegExp; zipQuestion: RegExp; zip: string; coverage: RegExp; urgency: RegExp;
  questions: readonly (readonly [string, RegExp])[]; details: string; photoAsk: RegExp; photoCheck: RegExp;
  photoYes: string; nameAddress: RegExp; contact: (j: Journey) => string; card: RegExp; send: string;
  cardsOut: RegExp; free: RegExp; list: RegExp; done: string; checkIn: RegExp; feedback: RegExp;
  quoteHeadings: string[]; quoteOrder: string; pickButton: (n: number) => string; terms: RegExp;
  back: string; finishHeading: RegExp; callInstead: string; called: string; phone: RegExp; code: string; finish: string; pickResult: string;
  license: (number: string) => string; forbiddenPick: RegExp;
}
export const ENGLISH: Locale = {
  consent: /Got it\. Next, a few quick questions\./, noConfirmation: /(?:reply|text|send)\s+(?:OK|YES|AGREE|CONFIRM|ACCEPT)\b|(?:confirm|accept|agree)\s+(?:your|to the|the)\s+(?:consent|terms)/i, zipQuestion: /\bZIP code\b/,
  zip: "86403", coverage: /send this to the 2 /, urgency: /How soon do you need this\?/,
  questions: [["2", /What kind of system/], ["1", /What's happening/], ["1", /About how old/],
    ["1", /error code or flashing light/], ["2", /Anything else/]], details: "Nothing else", photoAsk: /A photo or two/,
  photoCheck: /Reply YES/, photoYes: "YES", nameAddress: /first name.*address/is, contact: (j) => `${j.name} ${j.address}`,
  card: /Request \d+ is ready\. Take a look before it goes out: \S+ It goes out in 30 minutes\. Reply EDIT to change it, or SEND to send it now\.$/s,
  send: "SEND", cardsOut: /Request \d+ is out to 2 /, free: /Free for you\./, list: /Reply LIST/, done: "DONE", checkIn: /DONE/i, feedback: /private/i,
  quoteHeadings: ["Quote #1", "Quote #2"], quoteOrder: "Every eligible quote shown, in the order received.",
  pickButton: (n) => `Pick #${String(n)}`, terms: /^By picking, you agree to the Terms/, back: "Go back",
  finishHeading: /^Finish your pick for request \d+$/, callInstead: "Call me with the code instead",
  called: "We called your phone with a 6-digit code", phone: /^A phone call/, code: "6-digit code", finish: "Finish my pick",
  pickResult: "Done. The business has your pick.", license: (number) => `ROC #${number} showed Active on the ROC website`,
  forbiddenPick: /who lets|call window/i,
};

const BASE = keyedUrl();
const ACCOUNT = `AC${"0".repeat(32)}`;
const TO = "+15005550006";
export interface Candidate { id: string; email: string; phone: string }
export interface Journey {
  page: Page; control: Control; from: string; name: string; address: string;
  conversation: string; contact: string; job: string; path: string; pick: string;
  businesses: Candidate[]; selected: Candidate | undefined; fee: number; seen: Set<string>;
}
type Boundary = ReturnType<typeof logBoundary>;
interface ProofState { web: Boundary; worker: Boundary; captures: Capture[]; trace: string; first: (string | null)[]; webActivity?: { marker: string | undefined } }
const proofStates = new WeakMap<Journey, ProofState>();
function proofState(j: Journey): ProofState {
  const state = proofStates.get(j);
  if (!state) throw new Error("PLAN GAP: J1 proof boundary not initialized");
  return state;
}
function beginProof(j: Journey): void {
  if (!proofStates.has(j)) proofStates.set(j, { web: logBoundary("keyed-web"), worker: logBoundary("worker"), captures: [], trace: randomUUID(), first: [] });
}
interface Message { id: string; template: string; body: string | null; key: string; status: string }
/** New journey state, without manufacturing any lifecycle rows. */
export function journey(page: Page, control: Control, from: string, name: string, address: string): Journey {
  const j: Journey = { page, control, from, name, address, conversation: "", contact: "", job: "", path: "", pick: "", businesses: [], selected: undefined, fee: 0, seen: new Set() };
  beginProof(j);
  return j;
}
/**
 * Signed Twilio form delivery. `requestId` is the journey's own correlation UUID: the server logs a
 * canonical UUID `x-request-id` as the request span's ID (PRIV-016), the non-PII marker that ties a
 * keyed-web log range to this journey (T955, D-6795).
 */
export async function postForm(path: string, form: Record<string, string>, signature = twilioSignature(path, form), requestId?: string): Promise<Response> {
  const headers: Record<string, string> = { "content-type": "application/x-www-form-urlencoded", "x-twilio-signature": signature };
  if (requestId !== undefined) headers["x-request-id"] = requestId;
  return fetch(BASE + path, { method: "POST", headers, body: new URLSearchParams(form) });
}
/** Sends a fake homeowner text with a unique inbound SID, returning that SID. */
export async function text(j: Journey, body: string, sid = `SM${randomBytes(16).toString("hex")}`): Promise<string> {
  const form = { AccountSid: ACCOUNT, Body: body, From: j.from, MessageSid: sid, NumMedia: "0", To: TO };
  const reply = await postForm(TWILIO_SMS_PATH, form, undefined, proofState(j).trace);
  expect(reply.status).toBe(200);
  return sid;
}
/**
 * Outbox bodies survive sender scrubbing via the exact provider message key (T861); a row that
 * expired unsent (QH-007's close, D-4764) keeps its dropped body as `null`.
 */
export async function messages(j: Journey): Promise<Message[]> {
  const records = JSON.parse(psql(`SELECT coalesce(json_agg(json_build_object('id',id,'template',template_id,'body',body,'key',idempotency_key,'status',status) ORDER BY created_at), '[]') FROM messaging.outbox WHERE recipient_id='${j.contact}'`)) as Message[];
  return Promise.all(records.map(async (m) => {
    if (m.body !== null || m.status !== "sent") return m;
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
/**
 * CARD-022, as J2's `cardDay`: the ROC run's slot (the next hour) sends the cards, and a card sent
 * from 5 p.m. to about 6 p.m. Arizona has under MIN_LEFT (1 hour) at the next 5 p.m. slot, so
 * `digestSlot` finds no open-cards email; from 4 p.m. on, move to the next 8:30 a.m. first.
 */
async function cardDay(control: Control): Promise<void> {
  const date = new Date(await control.now());
  const minute = ((date.getUTCHours() + 17) % 24) * 60 + date.getUTCMinutes();
  if (minute >= 960) await control.advanceClock((510 - minute + 1440) * 60);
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
export async function start(j: Journey, body: string, _drive: Driver = MOUSE, locale: Locale = ENGLISH): Promise<void> {
  await daytime(j.control);
  const sid = await text(j, body);
  await text(j, body, sid);
  const row = psql(`SELECT c.id || '|' || h.contact_id FROM intake.conversation c JOIN intake.homeowner h ON h.id=c.homeowner_id JOIN messaging.inbox i ON i.id=c.first_inbox_id WHERE i.message_sid='${sid}'`);
  [j.conversation, j.contact] = row.split("|") as [string, string];
  expect(Boolean(j.conversation && j.contact)).toBe(true);
  const got = await messages(j);
  expect(got.map((m) => m.template).sort()).toEqual(["consent", "zip_question"]);
  expect(got.find((m) => m.template === "consent")?.body).toMatch(locale.consent);
  expect(got.find((m) => m.template === "consent")?.body).not.toMatch(locale.noConfirmation);
  expect(got.find((m) => m.template === "zip_question")?.body).toMatch(locale.zipQuestion);
  expect(psql(`SELECT channel FROM intake.consent_record WHERE conversation_id='${j.conversation}'`)).toBe("sms");
  expect(psql(`SELECT count(*) FROM intake.emergency_event WHERE conversation_id='${j.conversation}'`)).toBe("0");
  got.forEach((m) => j.seen.add(m.id));
  expect(psql(`SELECT count(*) FROM messaging.inbox WHERE message_sid='${sid}'`), "one inbox row for a replayed SID").toBe("1");
  proofState(j).first = ["consent", "zip_question"].map((template) => got.find((m) => m.template === template)?.body ?? null);
}
/**
 * M03 (D-6333): the first two texts' delivery order, from the fake carrier, read at the journey's
 * end. When the worker delivered no text to her number in the whole journey (homeowner texting not
 * live in this harness, D-6816), her consent row is still unsent and only the ordering vector is
 * narrowed to T961; the enqueue order and wording above stay proved.
 */
async function firstDelivery(j: Journey): Promise<void> {
  const sent = await j.control.sentTexts({ to: j.from });
  if (sent.length === 0) {
    expect(psql(`SELECT status FROM messaging.outbox WHERE recipient_id='${j.contact}' AND template_id='consent'`)).not.toBe("sent");
    return;
  }
  expect(sent.slice(0, 2).map((m) => m.body)).toEqual(proofState(j).first);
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
    // The worker queues its next daily run a moment after it starts or ends one, so wait for it.
    let due = "";
    await expect.poll(() => (due = psql(`SELECT id || '|' || run_at FROM core.task WHERE kind='licensing.daily_lists' AND dedupe_key LIKE 'licensing.daily_lists.roc.%' AND done_at IS NULL AND dead_at IS NULL ORDER BY run_at LIMIT 1`)), { message: "a queued daily ROC run", timeout: 30_000 }).not.toBe("");
    const [task = "", runAt = ""] = due.split("|");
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
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- setup has no browser interaction.
export async function seedHvac(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  await cardDay(j.control);
  const day = await importRoc(j.control);
  // D-6849: the ROC run's slot can fall before 8 a.m. Arizona, where QH-005 would hold the card emails.
  await daytime(j.control);
  const at = await j.control.now();
  const choices = ["AC not cooling", "AC not cooling", "furnace repair", "AC not cooling", "AC not cooling"];
  for (const [i, choice] of choices.entries()) seedCandidate(j, i, choice, { at, day });
}
/** Removes exactly this journey's fixture businesses (by their IDs), so a repeat run starts clean. */
export function dropHvac(j: Journey): void {
  if (j.businesses.length === 0) return;
  const ids = j.businesses.map((b) => `'${b.id}'`).join(",");
  psql(`UPDATE businesses.business SET status='removed', pause_reason=NULL, status_changed_at=now() WHERE id IN (${ids})`);
  // The fixture phones' directory digests are unique, so a repeat run could not file them again.
  psql(`DELETE FROM messaging.sender_directory WHERE business_id IN (${ids})`);
}
/** Initial business fixtures only; no quote, pick, release, or authorization seeded. */
function seedCandidate(j: Journey, i: number, choice: string, when: { at: string; day: string }): void {
  const { at, day } = when;
  const id = randomUUID(), mailbox = randomUUID(), line = randomUUID(), member = randomUUID();
  const email = `cooling-${String(i)}-${randomBytes(4).toString("hex")}@example.invalid`, phone = `+192855501${String(66 + i)}`;
  const license = LICENSES[i] ?? "";
  const bytes = (table: string, column: string, key: string, value: string): string => `decode('${seal(table, column, key, value).toString("hex")}','hex')`;
  j.businesses.push({ id, email, phone });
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
  // Separate writes keep FK order explicit; these are initial contact fixtures only. The sender
  // directory row is the one signup files for the owner's phone (CALL-012), so her calls are hers.
  psql(`WITH p AS (INSERT INTO businesses.staff_phone (id,business_id,linked_by,linked_at) VALUES ('${line}','${id}','${member}',now()) RETURNING id),
    v AS (INSERT INTO privacy.staff_phone (line_id,number) SELECT id,${bytes("privacy.staff_phone","number",line,phone)} FROM p),
    d AS (INSERT INTO messaging.sender_directory (line_id,index_version,digest,business_id) SELECT id,1,decode('${blindIndex("sender-dir", phone).toString("hex")}','hex'),'${id}' FROM p)
    INSERT INTO businesses.esign_consent (business_id,member_id,channel,wording_version,consented_at,line_id) SELECT '${id}','${member}','text','con019-v1',now(),id FROM p`);

  psql(`INSERT INTO businesses.mailbox_check (business_id,mailbox_id,open,sent_at,window_at,verified_at) VALUES ('${id}','${mailbox}',false,'${at}','${at}','${at}')`);
}
/** INT-016/017, D-6158: ZIP precedes urgency and the stored category/type is pinned. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function step2Zip(j: Journey, _drive: Driver = MOUSE, locale: Locale = ENGLISH): Promise<void> {
  const got = await say(j, locale.zip, ["coverage_count_many", "how_soon"]);
  expect(got.find((m) => m.template === "coverage_count_many")?.body).toMatch(locale.coverage);
  expect(got.find((m) => m.template === "how_soon")?.body).toMatch(locale.urgency);
  j.job = jobOf(j);
  expect(psql(`SELECT string_agg(question_id || '=' || choice, ',' ORDER BY question_id) FROM intake.intake_answer WHERE conversation_id='${j.conversation}' AND question_id IN ('trade_reading','job_type.hvac_repair')`)).toBe("job_type.hvac_repair=ac_not_cooling,trade_reading=hvac_repair");
}
/** INT-030/039/044: fixed HVAC question order and actual signed photo delivery. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function step3Questions(j: Journey, _drive: Driver = MOUSE, locale: Locale = ENGLISH): Promise<void> {
  for (const [answer, question] of locale.questions) {
    const got = await say(j, answer, ["trade_question"]);
    expect(got[0]?.body).toMatch(question);
  }
  const ask = await say(j, locale.details, ["photo_ask"]);
  expect(ask[0]?.body).toMatch(locale.photoAsk);
  const media = await picture(j);
  const shown = await notice(j, "photo_check");
  // INT-044: copied off the texting provider and deleted there once stored.
  await expect.poll(() => mediaStatus(media), { timeout: 30_000 }).toBe(404);
  expect(shown.body).toMatch(locale.photoCheck);
  const image = pathFrom(shown.body ?? "", /\/photos\/[a-zA-Z0-9_-]+/);
  const response = await j.page.request.get(BASE + image);
  expect(response.status()).toBe(200);
  expect(response.headers()["content-type"]).toContain("image/jpeg");
  expect(response.headers()["cache-control"]).toContain("no-store");
  expect((await say(j, locale.photoYes, ["name_address"]))[0]?.body).toMatch(locale.nameAddress);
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
export async function step4Card(j: Journey, _drive: Driver = MOUSE, locale: Locale = ENGLISH): Promise<void> {
  await text(j, locale.contact(j));
  // INT-041: the complete trade answers exceed two segments. Verify the linked preview before SEND.
  const card = await notice(j, "card_link");
  expect(card.body).toMatch(locale.card);
  const link = pathFrom(card.body ?? "", /\/q\/[a-zA-Z0-9_-]+/);
  const response = await j.page.request.get(BASE + link);
  expect(response.status()).toBe(200);
  const preview = await response.text();
  for (const answer of ["Central AC with an outside unit", "Not cooling", "Under 5 years"]) expect(preview.includes(answer)).toBe(true);
  for (const detail of [j.name, j.address, j.from]) {
    expect((card.body ?? "").includes(detail)).toBe(false);
    expect(preview.includes(detail)).toBe(false);
  }
  expect(psql(`SELECT count(*) FROM quotes.job_card WHERE job_id='${j.job}'`)).toBe("0");
  await text(j, locale.send);
  const ids = j.businesses.slice(0, 2).map((b) => b.id).sort();
  await expect.poll(() => psql(`SELECT business_id FROM quotes.job_card WHERE job_id='${j.job}' ORDER BY business_id`), { timeout: 30_000 }).toBe(ids.join("\n"));
  // TXT-032: the count is the 2 eligible businesses, never the heating-only or paused one.
  expect((await notice(j, "request_out")).body).toMatch(locale.cardsOut);
  // No updates question (no `web_updates_*`) or any other text beside the card and cards-out.
  const extra = (await messages(j)).filter((m) => !j.seen.has(m.id));
  expect(extra.map((m) => m.template), "only card_link and request_out after the contact").toEqual([]);
  expect(psql(`SELECT count(*) FROM privacy.contact WHERE id='${j.contact}' AND name IS NOT NULL AND address IS NOT NULL`)).toBe("1");
}
/** The queued-email drain's runs due at a given app time (messaging::email_due). */
const DRAIN_DUE = "FROM core.task WHERE kind='messaging.email_due' AND done_at IS NULL AND dead_at IS NULL AND run_at <= ";
/**
 * Find a delivered email, not a manufactured action token. The drain sends at most 6 due rows a
 * run, oldest first, once a minute of the app clock (email_due BATCH, DUE_EVERY), so rows the
 * earlier specs queued go first: each round moves the app clock a minute and waits for that run,
 * as `j4.ts` does (D-6849).
 */
export async function mail(j: Journey, email: string, matches: (m: SentEmail) => boolean): Promise<SentEmail> {
  const found = async (): Promise<SentEmail[]> => (await j.control.sentEmails({ to: email })).filter(matches);
  for (let round = 0; round < 20 && (await found()).length === 0; round += 1) {
    const now = await j.control.advanceClock(61);
    await expect.poll(() => psql(`SELECT count(*) ${DRAIN_DUE}'${now}'`), { timeout: 60_000 }).toBe("0");
  }
  const result = (await found()).at(-1);
  if (!result) throw new Error("expected email absent after 20 drain runs");
  return result;
}
/** Verify starts the stand-in recorded for `to` (T956's code-free attempt log). */
async function verifyStarts(to: string): Promise<number> {
  const reply = await fetch(`${STAND_IN}/_stand_in/twilio/verify/attempts?to=${encodeURIComponent(to)}`);
  expect(reply.status).toBe(200);
  return (await reply.json() as { attempts: { operation: string }[] }).attempts.filter((a) => a.operation === "start").length;
}
/** Sign in via a delivered card's notice link and the subsequent delivered sign-in email. */
export async function openBusiness(j: Journey, b: Candidate, m: SentEmail, drive: Driver = MOUSE): Promise<void> {
  await j.page.context().clearCookies();
  const link = pathFrom(m.text + " " + m.html, /\/b\/(?:jobs\/\d+|sign-in\?[^\s"<>]+|a\/[a-z_-]+\/[a-z0-9/-]+)/);
  await j.page.goto(BASE + link);
  const p = j.page;
  // A business that signed up already holds a used sign-in email and a used Verify code: use only this visit's.
  const earlier = new Set((await j.control.sentEmails({ to: b.email })).map((e) => e.id));
  const starts = [await verifyStarts(b.phone), await verifyStarts(b.email)];
  if (await p.getByRole("button", { name: "Sign in", exact: true }).isVisible()) {
    await drive.press(p.getByRole("button", { name: "Sign in", exact: true }));
  } else if (!(await p.getByRole("heading", { name: "Job card" }).isVisible())) {
    await p.goto(BASE + "/b/sign-in");
    await drive.type(p.locator("#email"), b.email);
    await drive.press(p.getByRole("button", { name: "Email me a sign-in link" }));
    // The email can arrive before the POST's page has finished loading. Let the
    // sentinel capture its document before we follow the emailed link.
    await expect(p.locator("#signin-sent")).toHaveText("Check your email");
    await p.waitForLoadState();
  } else { return; }
  const sign = await mail(j, b.email, (e) => !earlier.has(e.id) && /\/b\/sign-in\/[a-zA-Z0-9_-]+/.test(e.text + e.html));
  await p.goto(BASE + pathFrom(sign.text + sign.html, /\/b\/sign-in\/[a-zA-Z0-9_-]+(?:\?job=\d+)?/));
  await drive.press(p.getByRole("button", { name: "Sign in", exact: true }));
  const codeField = p.getByLabel("Sign-in code");
  if (await codeField.isVisible()) {
    // The code Verify sent on this visit: to the member's texting line, else by Verify's email channel.
    let code: string | undefined;
    for (const [i, to] of [b.phone, b.email].entries()) {
      if (code === undefined && await verifyStarts(to) > (starts[i] ?? 0)) {
        code = (await (await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(to)}`)).json() as { code?: string }).code;
      }
    }
    if (!code) {
      const codeMail = await mail(j, b.email, (e) => !earlier.has(e.id) && /sign.in code/i.test(e.subject));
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
export async function fillQuote(j: Journey, diagnostic: boolean, note: string, drive: Driver = MOUSE, visitFee = "89"): Promise<void> {
  const p = j.page;
  await drive.type(p.getByLabel(diagnostic ? "Visit fee ($)" : "Price ($)", { exact: true }), diagnostic ? visitFee : "650.00");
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
/**
 * Both diagnostic quotes through real card emails, no minted tokens. WORD-005: business 1 quotes
 * first at the higher fee, so a page ranked by name, licence number or fee would show business 0
 * first; from here on `j.businesses` starts with the two quoters in arrival order.
 */
export async function step5Quotes(j: Journey, drive: Driver = MOUSE, locale: Locale = ENGLISH): Promise<void> {
  const quoters = j.businesses.slice(0, 2).reverse();
  const licences = LICENSES.slice(0, 2).reverse();
  j.businesses = [...quoters, ...j.businesses.slice(2)];
  for (const b of quoters) {
    const m = await mail(j, b.email, (e) => /Quote by/i.test(e.subject + e.text));
    await openBusiness(j, b, m, drive);
    await expect(j.page.locator("#job-photos img")).toHaveCount(1);
    const cardPage = await j.page.locator("main").innerText();
    proofState(j).captures.push(evidence(j, "jobCard", "preRelease", cardPage, "Job card"));
  }
  await digestSlot(j.control);
  for (const [i, b] of quoters.entries()) {
    const digest = await mail(j, b.email, (e) => QUOTE_LINK.test(e.text + e.html));
    await j.page.context().clearCookies();
    await j.page.goto(BASE + pathFrom(digest.text + " " + digest.html, QUOTE_LINK));
    await fillQuote(j, true, `Diagnostic visit, example ${String(i + 1)}`, drive, i === 0 ? "95" : "89");
    expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("1");
    if (i === 0) {
      const first = await notice(j, "first_quote");
      expect(first.body).toMatch(locale.free);
      expect(first.body).toMatch(locale.list);
      j.path = pathFrom(first.body ?? "", /\/q\/[0-9a-f]+/);
    }
  }
  await settleQuoteUpdate(j);
  const all = await notice(j, "quote_update");
  j.path = pathFrom(all.body ?? "", /\/q\/[0-9a-f]+/);
  await j.page.context().clearCookies();
  await j.page.goto(BASE + j.path);
  await expect(j.page.locator("#quotes > li h2")).toHaveText(locale.quoteHeadings);
  await expect(j.page.locator("main")).toContainText(locale.quoteOrder);
  await expect(j.page.locator("#quote-status")).toHaveAttribute("role", "status");
  for (const i of [1, 2]) {
    const q = j.page.locator(`#quote-${String(i)}`);
    await expect(q).toContainText(`Diagnostic visit, example ${String(i)}`);
    // PICK-041: the licence number with its record line (LIC-026), the quoter's own fixture ROC number.
    await expect(q).toContainText(locale.license((licences[i - 1] ?? "").replace(/^ROC/, "")));
    await expect(q.getByRole("link", { name: /Google/i })).toBeVisible();
    await expect(q.getByRole("link", { name: /Yelp/i })).toBeVisible();
  }
}
/** Required share, Go back, bad and good Verify code, one real pick. */
export async function pickQuote(j: Journey, n: number, drive: Driver = MOUSE, locale: Locale = ENGLISH): Promise<void> {
  const p = j.page;
  await p.context().clearCookies();
  await p.goto(BASE + j.path);
  const button = p.getByRole("button", { name: locale.pickButton(n) });
  await drive.press(button);
  await expect(p.locator("#share")).not.toBeChecked();
  await drive.press(p.locator("#final-pick"));
  expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
  await expect(p.locator("#final-pick + #terms-line")).toHaveText(locale.terms);
  await drive.press(p.getByRole("link", { name: locale.back }));
  await drive.press(button);
  await drive.choose(p.locator("#share"));
  await drive.press(p.locator("#final-pick"));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText(locale.finishHeading);
  await expect(p.getByText(locale.forbiddenPick)).toHaveCount(0);
  // PICK-029, D-6816: texting is not live for her, so the page offers the call; her tap places it.
  await drive.press(p.getByRole("button", { name: locale.callInstead }));
  await expect(p.getByText(locale.called)).toBeVisible();
  await drive.choose(p.getByLabel(locale.phone));
  const codeReply = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(j.from)}`);
  const code = (await codeReply.json() as { code: string }).code;
  expect(code).toMatch(/^\d{6}$/);
  await drive.type(p.getByLabel(locale.code), code === "000000" ? "111111" : "000000");
  await drive.press(p.getByRole("button", { name: locale.finish }));
  await expect(p.locator("#code-error")).toBeVisible();
  expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
  await drive.choose(p.getByLabel(locale.phone));
  await drive.type(p.getByLabel(locale.code), code);
  await drive.press(p.getByRole("button", { name: locale.finish }));
  await expect(p.locator("#pick-result")).toBeFocused();
  await expect(p.locator("#pick-result")).toHaveText(locale.pickResult);
  expect(psql(`SELECT channel FROM intake.terms_acceptance WHERE conversation_id='${j.conversation}'`)).toBe("quote_page");
  j.pick = psql(`SELECT id FROM picks.pick WHERE job_id='${j.job}'`);
  expect(j.pick).toMatch(/^[0-9a-f-]{36}$/);
  j.selected = j.businesses[n - 1];
  expect(psql(`SELECT business_id FROM picks.pick WHERE id='${j.pick}'`)).toBe(j.selected?.id);
}
/** Pick #2 is the J1 choice; T851 reuses pickQuote for its firm quote. */
export async function step6Pick(j: Journey, drive: Driver = MOUSE, locale: Locale = ENGLISH): Promise<void> { await pickQuote(j, 2, drive, locale); }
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
  const link = pathFrom(m.text + " " + m.html, CONFIRM_LINK);
  const reminderHash = await reminderLink(j, b);
  const linkHash = confirmLinkHash(j, b, link);
  expect(linkHash).not.toBe(reminderHash);
  await p.goto(BASE + link);
  expect(psql(`SELECT used_at IS NULL FROM portals.login_link WHERE token_sha256=decode('${linkHash}','hex')`)).toBe("t");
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
  const shown = (await p.locator("#save-card-text").textContent() ?? "").trim();
  expect(shown).toMatch(/^I authorize /);
  expect(psql(`SELECT count(*) FROM payments.card_authorization WHERE business_id='${b.id}'`)).toBe("0");
  await capturePreRelease(j);
  await sentinelPreRelease(j, b, p);
  await drive.press(p.getByRole("button", { name: `Confirm and pay $${String(j.fee / 100)}` }));
  await expect(p.locator("#confirm-status")).toHaveText(WAITING);
  expect(closing(b.id, j.pick, j.job).releases).toBe(0);
  await replayPayment(j);
  await expect.poll(() => closing(b.id, j.pick, j.job).releases, { timeout: 30_000 }).toBe(1);
  expect(closing(b.id, j.pick, j.job).basis).toBe("paid");
  // FEE-015 (T567, D-6725): the press stored the shown text with one version; saving the card writes
  // its own row for the payment method (`payments::insert_card`), so the row count is not fixed.
  const stored = psql(`SELECT count(DISTINCT version) || '|' || bool_and(text = '${shown.replaceAll("'", "''")}')
    FROM payments.card_authorization WHERE business_id='${b.id}'`);
  expect(stored).toBe("1|true");
  expect(psql(`SELECT used_at IS NOT NULL FROM portals.login_link WHERE token_sha256=decode('${linkHash}','hex')`)).toBe("t");
  await p.goto(`${BASE}/b/picks/${j.pick}`);
  // PICK-024, D-6827: the release page shows her first name and the address, never her surname.
  const [first = "", ...rest] = j.name.split(" ");
  await expect(p.locator("main")).toContainText(first);
  await expect(p.locator("main")).toContainText(j.address);
  for (const part of rest) expect((await p.locator("main").innerText()).includes(part)).toBe(false);
  expect((await p.locator("main").innerText()).includes(j.from)).toBe(false);
  expect((await p.locator("main").innerText()).replace(/[^0-9]/g, "").includes(j.from.slice(2))).toBe(false);
  sentinels.get(j)?.page("released-view", "business", b.id, j.job, await p.locator("main").innerText(), 0);
}
const CONFIRM_LINK = /\/b\/a\/confirm\/[a-z0-9/-]+/;
// PICK-037: only the first reminder (confirm_reminders.rs:246), never "Last reminder" (:251).
const REMINDER = /: Reminder: accept job \d+ by /;
/**
 * PICK-037, D-6333 M02: the worker's first Confirm reminder (picks::reminder_run) is delivered
 * with its own Confirm link for the same pick and owner, unused; the clock moves only to each
 * reminder run, which waits out quiet hours as a re-queued run. Returns the link's token hash.
 */
async function reminderLink(j: Journey, b: Candidate): Promise<string> {
  const open = `FROM core.task WHERE kind='picks.confirm_reminder' AND payload->>'pick'='${j.pick}' AND done_at IS NULL AND dead_at IS NULL`;
  const queued = (): boolean => psql(`SELECT count(*) FROM core.task WHERE kind <> 'picks.confirm_reminder' AND dedupe_key LIKE '%.confirm_reminder.${j.pick}.%'`) !== "0";
  for (let n = 0; n < 3 && !queued(); n += 1) {
    const runAt = psql(`SELECT min(run_at) ${open}`);
    expect(runAt.length, "a queued Confirm reminder run").toBeGreaterThan(0);
    const wait = Math.ceil((Date.parse(runAt) - Date.parse(await j.control.now())) / 1000);
    if (wait > 0) await j.control.advanceClock(wait + 1);
    await expect.poll(() => psql(`SELECT count(*) ${open} AND run_at <= '${runAt}'`), { timeout: 60_000 }).toBe("0");
  }
  const reminder = await mail(j, b.email, (e) => REMINDER.test(e.subject));
  return confirmLinkHash(j, b, pathFrom(reminder.text + " " + reminder.html, CONFIRM_LINK));
}
/** Read the real token binding; never create or alter a login link. */
function confirmLinkHash(j: Journey, b: Candidate, path: string): string {
  const [, , , kind = "", object = "", token = ""] = path.split("/");
  expect(kind).toBe("confirm"); expect(object).toBe(j.pick); expect(token).not.toBe("");
  const hash = createHash("sha256").update(`action:${kind}:${object}:${token}`).digest("hex");
  expect(psql(`SELECT count(*) FROM portals.login_link l JOIN businesses.team_member m ON m.id=l.member_id
    WHERE l.token_sha256=decode('${hash}','hex') AND l.business_id='${b.id}' AND m.business_id='${b.id}' AND m.is_owner AND l.used_at IS NULL`)).toBe("1");
  return hash;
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
  // CALL-007: the single eligible line connects directly to her, shown the job's pool number; a PIN prompt is a regression.
  expect(/<Dial\b[^>]*\bcallerId="([^"]*)"/.exec(xml)?.[1]).toBe(number);
  expect([...xml.matchAll(/<Number\b[^>]*>([^<]*)<\/Number>/g)].map((n) => n[1])).toEqual([j.from]);
  expect(xml).not.toMatch(/<Gather(?:\s|>)|\bPIN\b/i);
  const final = await postForm("/webhooks/twilio/voice/dialed-status", { CallSid: leg, ParentCallSid: parent, CallStatus: "completed", CallDuration: "50", AnsweredBy: "human" });
  expect(final.status).toBe(200);
  expect(psql(`SELECT caller || '|' || answered_by || '|' || length_seconds FROM calls.call_log WHERE call_sid='${leg}'`)).toBe("business|person|50");
}
/**
 * JOB-017: once no task of the job or pick is due and open, the IDs of her outbox rows, of the
 * job's and pick's tasks (done or not), of their audit rows (e.g. `jobs.check_in_answer`) and of
 * the emails naming either, for an exact before-and-after comparison.
 */
async function settled(j: Journey): Promise<string> {
  const scope = `FROM core.task WHERE (payload->>'job'='${j.job}' OR payload->>'pick'='${j.pick}')`;
  const now = await j.control.now();
  await expect.poll(() => psql(`SELECT count(*) ${scope} AND done_at IS NULL AND dead_at IS NULL AND run_at <= '${now}'`), { timeout: 60_000 }).toBe("0");
  const ids = (from: string): string => psql(`SELECT coalesce(string_agg(id::text, ',' ORDER BY id), '') ${from}`);
  const tasks = ids(scope);
  const audits = ids(`FROM ops.audit_log WHERE subject_id IN ('${j.job}','${j.pick}')`);
  const emails = ids(`FROM messaging.email_outbox WHERE subject_ids && ARRAY['${j.job}','${j.pick}']::uuid[]`);
  expect(audits.length, "the job's audit rows").toBeGreaterThan(0);
  expect(emails.length, "the job's emails").toBeGreaterThan(0);
  return `${(await messages(j)).map((m) => m.id).join(",")}|${tasks}|${audits}|${emails}`;
}
/** D-7125: waits (60 s) until no `core.task` row matching `where` is due at the app clock and still open. */
async function dueDone(control: Control, where: string): Promise<void> {
  const open = `SELECT count(*) FROM core.task WHERE (${where}) AND done_at IS NULL AND dead_at IS NULL AND run_at <= `;
  await expect.poll(async () => psql(`${open}'${await control.now()}'`), { timeout: 60_000 }).toBe("0");
}
/**
 * D-6968 (9) and the J1 sentinel's exact closing inventory both require DONE/LISTO
 * to expire a queued check-in. The other J1 variants keep their normal sender.
 * Hold the sender's next task in this test's database. The worker claims with SKIP LOCKED,
 * so check-in, final status and email still run. The app alone writes the outbox and
 * expires the check-in. Ending psql's input rolls back the lock even if a check fails.
 */
export async function dayThreeQueued(j: Journey, locale: Locale = ENGLISH): Promise<void> {
  // The preceding call notice must reach the fake carrier before the sender is held.
  const call = await notice(j, "whos_calling");
  await daytime(j.control);
  await j.control.advanceClock(61);
  await expect.poll(() => psql(`SELECT status FROM messaging.outbox WHERE id='${call.id}'`),
    { timeout: 60_000, message: "the call notice was sent before the check-in" }).toBe("sent");
  const sender = spawn("psql", [process.env.DATABASE_URL ?? "", "-X", "-qAt", "-v", "ON_ERROR_STOP=1"]);
  const closed = new Promise<number | null>((resolve, reject) => {
    sender.once("close", resolve);
    sender.once("error", reject);
  });
  const lines = createInterface({ input: sender.stdout });
  try {
    sender.stdin.write(`BEGIN;
      SELECT count(*) FROM (SELECT id FROM core.task WHERE kind='messaging.send_due'
        AND done_at IS NULL AND dead_at IS NULL AND lease_owner IS NULL FOR UPDATE) held;
`);
    const held = await lines[Symbol.asyncIterator]().next();
    expect(Number(held.value), "the next sender is held until DONE or LISTO").toBeGreaterThan(0);
    await dayThree(j, MOUSE, locale);
    await expect.poll(() => psql(`SELECT status FROM messaging.outbox
      WHERE recipient_id='${j.contact}' AND template_id='check_in_day3'`)).toBe("expired");
  } finally {
    sender.stdin.end();
    lines.close();
    expect(await closed, "the sender lock was released").toBe(0);
  }
}
/** Day-three worker task, real DONE and idempotent second DONE. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function dayThree(j: Journey, _drive: Driver = MOUSE, locale: Locale = ENGLISH): Promise<void> {
  // The release's emails (PICK-026 notice, release notice, receipt) go before the clock moves on:
  // the drain drops an email still queued 72 hours later (messaging::email_due EXPIRE_AFTER).
  // D-7125: the receipt row exists only after payments.receipt then messaging.charge_receipt run.
  await dueDone(j.control, `payload->>'job'='${j.job}' OR payload->>'pick'='${j.pick}'`);
  await expect.poll(() => psql(`SELECT count(*) FROM messaging.email_outbox WHERE status IN ('queued','sending')
    AND subject_ids && ARRAY['${j.job}','${j.pick}']::uuid[]`), { timeout: 150_000 }).toBe("0");
  expect(psql(`SELECT count(*) FROM messaging.email_outbox WHERE status='dropped' AND subject_ids && ARRAY['${j.job}','${j.pick}']::uuid[]`)).toBe("0");
  const due = psql(`SELECT run_at FROM core.task WHERE payload->>'job'='${j.job}' AND payload->>'template'='check_in_day3' ORDER BY run_at LIMIT 1`);
  expect(due.length).toBeGreaterThan(0);
  const seconds = Math.ceil((Date.parse(due) - Date.parse(await j.control.now())) / 1000);
  expect(seconds).toBeGreaterThanOrEqual(0);
  await j.control.advanceClock(seconds + 1);
  await daytime(j.control);
  // The multi-day jump makes other jobs due too. Let this job's check-in and the
  // homeowner text it enqueues finish before checking the actual outbox message.
  await dueDone(j.control, `kind IN ('jobs.check_in','jobs.homeowner_text') AND payload->>'job'='${j.job}' AND payload->>'template'='check_in_day3'`);
  expect((await notice(j, "check_in_day3")).body).toMatch(locale.checkIn);
  const doneSid = await text(j, locale.done);
  await expect.poll(() => psql(`SELECT status FROM jobs.job WHERE id='${j.job}'`)).toBe("done");
  expect((await notice(j, "feedback_request")).body).toMatch(locale.feedback);
  // JOB-017: a second DONE (new message ID) and the carrier's retry add no text and no task.
  const before = await settled(j);
  await text(j, locale.done);
  // SEC-017: the carrier's retry of the same DONE is one inbox row; the web log's repeat line is
  // also the post-release keyed-web capture's journey marker (T955).
  await text(j, locale.done, doneSid);
  expect(psql(`SELECT count(*) FROM messaging.inbox WHERE message_sid='${doneSid}'`)).toBe("1");
  expect(await settled(j)).toBe(before);
  expect((await messages(j)).filter((m) => m.template === "feedback_request").length).toBe(1);
  const other = j.businesses[0];
  if (!other) throw new Error("no other quoter");
  await mail(j, other.email, (e) => /went to another business this time/i.test(e.text));
  expect((await j.control.sentEmails({ to: other.email })).filter((e) => /went to another business this time/i.test(e.text)).length).toBe(1);
}
/** Capture actual bytes, with a positive journey marker; no synthetic capture may certify the journey. */
function evidence(j: Journey, surface: Surface, stage: Stage, content: string, activity: string): Capture {
  expect(activity.length > 0 && content.includes(activity), `${surface} positive activity`).toBe(true);
  return { surface, stage, run: proofState(j).web.run, start: 0, end: Buffer.byteLength(content), text: content,
    complete: true, observedActivity: true, authorizedRelease: false };
}
/** Full dump includes encrypted vault rows too (strictly stronger than excluding the vault). */
function databaseEvidence(j: Journey, stage: Stage): Capture {
  const dump = spawnSync("pg_dump", [process.env.DATABASE_URL ?? "", "--data-only"], { encoding: "utf8", maxBuffer: 1 << 28 });
  expect(dump.status).toBe(0);
  return evidence(j, "database", stage, dump.stdout, j.job);
}
/** Decrypt actual vault bytes using the same version/AAD format as keyed.ts; never copy the input as observation. */
function vaultValue(j: Journey, column: "name" | "address" | "phone"): string {
  const bytes = Buffer.from(psql(`SELECT encode(${column},'hex') FROM privacy.contact WHERE id='${j.contact}'`), "hex");
  expect(bytes.length).toBeGreaterThan(30);
  expect(bytes.readUInt16BE(0)).toBe(1);
  const key = Buffer.from(keyedSecrets().vaultKey.split(":")[1] ?? "", "base64");
  const cipher = createDecipheriv("aes-256-gcm", key, bytes.subarray(2, 14));
  cipher.setAAD(Buffer.from(`privacy.contact|${column}|${j.contact}|v1`));
  cipher.setAuthTag(bytes.subarray(-16));
  return Buffer.concat([cipher.update(bytes.subarray(14, -16)), cipher.final()]).toString("utf8");
}
/** The keyed-web log's journey marker: by default the request span carrying this journey's own request ID. */
function webMarker(j: Journey): string | undefined {
  const state = proofState(j);
  return state.webActivity ? state.webActivity.marker : `"request_id":"${state.trace}"`;
}
/**
 * D-6922: a web-and-email journey posts no signed Twilio form, and the keyed web binary logs no line in a
 * web page's request span, so its caller names the keyed-web activity marker, or `undefined` to skip that
 * one log capture (residual T958, as j2_full's PAID). The default stays the SMS request-ID marker.
 */
export function webActivity(j: Journey, marker: string | undefined): void { proofState(j).webActivity = { marker }; }
/** The worker log's journey marker: the run line of this job's one task matching `where`. */
function taskMarker(j: Journey, where: string): string {
  const row = psql(`SELECT id || '|' || kind FROM core.task WHERE payload->>'job'='${j.job}' AND ${where} AND done_at IS NOT NULL`);
  expect(row.split("\n"), "exactly one such task").toHaveLength(1);
  const [id = "", kind = ""] = row.split("|");
  expect(id, "the journey's task ran").toMatch(/^\d+$/);
  return `"task":${id},"kind":"${kind}"`;
}
function readVault(j: Journey): Sentinel {
  return { name: vaultValue(j, "name"), phone: vaultValue(j, "phone"), address: vaultValue(j, "address") };
}
/** Check real card payloads, all delivered candidate emails and real bounded log ranges before payment. */
async function capturePreRelease(j: Journey): Promise<void> {
  const state = proofState(j);
  const vault = readVault(j);
  expect(vault, "positive vault sentinel").toEqual({ name: j.name, phone: j.from, address: j.address });
  state.captures.push(databaseEvidence(j, "preRelease"));
  const cards = psql(`SELECT coalesce(json_agg(c), '[]') FROM quotes.job_card c WHERE job_id='${j.job}'`);
  expect((JSON.parse(cards) as unknown[]).length).toBe(2);
  state.captures.push(evidence(j, "jobCard", "preRelease", cards, j.job));
  for (const [i, b] of j.businesses.entries()) {
    const emails = await j.control.sentEmails({ to: b.email });
    expect(emails.some((m) => /Quote by/i.test(m.subject + m.text)), "eligible delivered card notice").toBe(i < 2);
    if (emails.length > 0) state.captures.push(evidence(j, "businessMessage", "preRelease", JSON.stringify(emails), b.email));
    const texts = await j.control.sentTexts({ to: b.phone });
    if (texts.length > 0) state.captures.push(evidence(j, "businessMessage", "preRelease", JSON.stringify(texts), b.phone));
  }
  // Fail closed if the actual Rust logs do not expose a journey-specific non-PII marker.
  const marker = webMarker(j);
  if (marker !== undefined) {
    const web = captureLog("keyed-web", state.web, "preRelease", marker);
    state.captures.push(web);
    state.web = { ...state.web, end: web.end };
  }
  const worker = captureLog("worker", state.worker, "preRelease", taskMarker(j, "kind='intake.cards_approved'"));
  state.captures.push(worker);
  state.worker = { ...state.worker, end: worker.end };
}
/** Page exhaustively instead of silently missing a duplicate charge beyond the first 100. */
async function providerMoney(j: Journey): Promise<Observed["provider"]> {
  interface Charge { id: string; metadata?: { pick_id?: string }; status: string; amount: number }
  const rows = await allProviderRows<Charge>(async (after) => {
    const query = new URLSearchParams({ "created[gte]": "0", limit: "100" });
    if (after !== undefined) query.set("starting_after", after);
    const response = await j.page.request.get(`${STAND_IN}/stripe/v1/charges?${query.toString()}`, { headers: { authorization: `Bearer sk_test_${"e2e".repeat(4)}` } });
    expect(response.status()).toBe(200);
    return await response.json() as { data: Charge[]; has_more: boolean };
  });
  return rows.filter((row) => row.metadata?.pick_id === j.pick && row.status === "succeeded")
    .map((row) => ({ kind: "charge", cents: row.amount, reference: row.metadata?.pick_id ?? "" }));
}
/** Actual lifecycle transitions and corresponding audit rows have independent sources. */
function auditEvidence(j: Journey): { expected: Expected["audits"]; observed: Observed["audits"] } {
  const transitions = psql(`SELECT from_status || '|' || to_status FROM jobs.status_history WHERE job_id='${j.job}' ORDER BY id`).split("\n");
  // D-4349: the Confirm press moves the job to Payment pending; the paid webhook to Connected.
  expect(transitions).toEqual(["intake|open", "open|quotes_ready", "quotes_ready|awaiting_confirm",
    "awaiting_confirm|payment_pending", "payment_pending|connected", "connected|done"]);
  const audited = psql(`SELECT from_status || '|' || to_status FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND action='status_changed' ORDER BY id`).split("\n");
  expect(audited).toEqual(transitions);
  const rows = (moves: string[]): Expected["audits"] => moves.map((transition) => ({ action: "status_changed", subject: j.job, transition }));
  return { expected: rows(transitions), observed: rows(audited) };
}
/** Planted controls modify only an in-memory copy of each collected surface, never application evidence. */
function plantedControls(fake: Sentinel, want: Expected, got: Observed): void {
  for (const surface of new Set(got.captures.map((c) => c.surface))) {
    const target = got.captures.find((c) => c.surface === surface && c.stage === "preRelease");
    if (!target) throw new Error("missing planted-control surface");
    const text = `${target.text}\n${fake.phone}`;
    const planted = { ...target, text, end: target.start + Buffer.byteLength(text) };
    expect(() => { proveJourney(fake, got.run, want, { ...got, captures: got.captures.map((c) => c === target ? planted : c) }); }).toThrow(`sentinel leak on ${surface}`);
  }
  for (const target of got.captures.filter((c) => c.surface === "businessMessage" && c.stage === "postRelease")) {
    for (const value of target.authorizedRelease ? [fake.phone] : [fake.phone, fake.address]) {
      const text = `${target.text}\n${value}`;
      const planted = { ...target, text, end: target.start + Buffer.byteLength(text) };
      expect(() => { proveJourney(fake, got.run, want, { ...got, captures: got.captures.map((c) => c === target ? planted : c) }); }).toThrow("sentinel leak on businessMessage");
    }
  }
}
/**
 * The ledger stripe-mock implies for this pick, to the cent: each succeeded charge, then its balance
 * transaction's processing fee (FEE-028's ledger kinds). journey_proof's money model holds charges
 * and refunds only, so the fee is reconciled here.
 */
async function stripeLedger(j: Journey): Promise<string> {
  interface Charge { metadata?: { pick_id?: string }; status: string; amount: number; balance_transaction: { fee: number } }
  const reply = await j.page.request.get(`${STAND_IN}/stripe/v1/charges?created[gte]=0&limit=100&expand[]=data.balance_transaction`,
    { headers: { authorization: `Bearer sk_test_${"e2e".repeat(4)}` } });
  expect(reply.status()).toBe(200);
  const listed = (await reply.json() as { data: Charge[]; has_more: boolean });
  expect(listed.has_more).toBe(false);
  const mine = listed.data.filter((c) => c.metadata?.pick_id === j.pick && c.status === "succeeded");
  expect(mine.length).toBe(1);
  return mine.map((c) => `charge:${String(c.amount)},processing-fee:${String(c.balance_transaction.fee)}`).join(",");
}
/**
 * Business messages after the release (PICK-023, PICK-026, TD-PRIV-02), positive first: the picked
 * business's release notice is an authorized release (first name and address allowed, never her
 * phone); the other quoter's PICK-026 notice is not, so it may carry none of her details.
 */
async function releaseMessages(j: Journey, selected: Candidate, other: Candidate): Promise<Capture[]> {
  const notice = "is confirmed. Sign in to see the homeowner's details";
  const lost = "went to another business this time";
  const picked = (): Promise<SentEmail[]> => j.control.sentEmails({ to: selected.email });
  await expect.poll(async () => (await picked()).filter((e) => e.text.includes(notice)).length, { timeout: 30_000 }).toBe(1);
  const released = (content: string, activity: string): Capture =>
    ({ ...evidence(j, "businessMessage", "postRelease", content, activity), authorizedRelease: true, recipient: selected.id });
  const emails = JSON.stringify(await picked());
  const captures = [released(emails, notice)];
  const texts = await j.control.sentTexts({ to: selected.phone });
  if (texts.length > 0) captures.push(released(JSON.stringify(texts), selected.phone));
  const others = JSON.stringify(await j.control.sentEmails({ to: other.email }));
  captures.push({ ...evidence(j, "businessMessage", "postRelease", others, lost), recipient: other.id });
  return captures;
}
/** Exact paid outcome, with real ledger, release and notice records (not seed data). */
async function paidProof(j: Journey, m: Message[]): Promise<void> {
  const selected = j.selected, other = j.businesses[0];
  if (!selected || !other) throw new Error("missing J1 candidate");
  const state = proofState(j), fake = { name: j.name, phone: j.from, address: j.address };
  const audits = auditEvidence(j);
  const noticeKinds = ["consent", "zip_question", "request_out", "first_quote", "check_in_day3", "feedback_request"];
  const expectedNotices = noticeKinds.map((kind) => ({ kind, recipient: j.contact }));
  const actualNotices = m.filter((row) => noticeKinds.includes(row.template)).map((row) => ({ kind: row.template, recipient: j.contact }));
  expectedNotices.push({ kind: "other_quoter", recipient: other.id });
  for (const email of await j.control.sentEmails({ to: other.email })) {
    if (/went to another business this time/i.test(email.text)) actualNotices.push({ kind: "other_quoter", recipient: other.id });
  }
  const expectedMoney = [{ kind: "charge" as const, cents: j.fee, reference: j.pick }];
  const ledger = JSON.parse(psql(`SELECT coalesce(json_agg(json_build_object('kind',kind,'cents',amount_cents,'reference',job_id)), '[]') FROM payments.ledger_entry WHERE job_id='${j.job}' AND kind IN ('charge','refund')`)) as Observed["ledger"];
  const releases = psql(`SELECT business_id FROM picks.release WHERE pick_id='${j.pick}' ORDER BY business_id`).split("\n").filter(Boolean);
  const want: Expected = { outcome: "paid", notices: expectedNotices, provider: expectedMoney,
    ledger: [{ kind: "charge", cents: j.fee, reference: j.job }], releases: [selected.id], audits: audits.expected };
  state.captures.push(databaseEvidence(j, "postRelease"));
  state.captures.push(...await releaseMessages(j, selected, other));
  const marker = webMarker(j);
  if (marker !== undefined) state.captures.push(captureLog("keyed-web", state.web, "postRelease", marker));
  state.captures.push(captureLog("worker", state.worker, "postRelease", taskMarker(j, "kind='jobs.check_in' AND payload->>'template'='check_in_day3'")));
  const got: Observed = { outcome: closing(selected.id, j.pick, j.job).basis === "paid" ? "paid" : "notReached",
    notices: actualNotices, provider: await providerMoney(j), ledger, releases, audits: audits.observed,
    run: state.web.run, vault: readVault(j), captures: state.captures };
  proveJourney(fake, got.run, want, got);
  plantedControls(fake, want, got);
}
/** Four positive-first closing invariants; contact values never printed in assertion labels. */
// eslint-disable-next-line @typescript-eslint/no-unused-vars -- D-5979: every step takes a Driver; this one drives texts only.
export async function closingChecks(j: Journey, _drive: Driver = MOUSE): Promise<void> {
  if (!j.selected) throw new Error("no selected business");
  const m = await messages(j);
  expect(m.length).toBeGreaterThan(0);
  expect(new Set(m.map((x) => x.key)).size).toBe(m.length);
  const sent = await j.control.sentTexts({ to: j.from });
  expect(new Set(sent.map((row) => row.body)).size).toBe(sent.length);
  await firstDelivery(j);
  expect(psql(`SELECT count(*) FROM (SELECT template_id,recipient_id,subject_ids FROM messaging.outbox WHERE recipient_id='${j.contact}' GROUP BY 1,2,3 HAVING count(*)>1) d`)).toBe("0");
  expect(await standInCharges(j.page.request, j.pick)).toEqual([j.fee]);
  const close = closing(j.selected.id, j.pick, j.job);
  expect(close.charges).toBe(1);
  expect(close.ledger).toBe(await stripeLedger(j));
  expect(close.releases).toBe(1);
  expect(psql(`SELECT status FROM jobs.job WHERE id='${j.job}'`)).toBe("done");
  await paidProof(j, m);
  expect(await callsTo(j.page.request, j.businesses.map((b) => b.phone))).toEqual([]);
}

/** TD-PRIV-02 (T970): the sentinel run's inventory; absent, every step runs exactly as before. */
const sentinels = new WeakMap<Journey, Inventory>();
/** Her texts up to the Confirm page (`start`, `say`, step 3's five answers and photo, `notice`, step 6's page pick). */
const J1_TEXTS = ["consent", "zip_question", "how_soon", "coverage_count_many", ...Array<string>(5).fill("trade_question"), "photo_ask", "photo_check", "name_address", "card_link", "request_out", "first_quote", "quote_update"];
/** One business email `template` naming `subjects` (D-6967). */
function mailTo(template: string, subjects: readonly string[]): Declared {
  return { surface: "email", template, subjects };
}
/**
 * The pre-release checkpoint on the business Confirm page before the press, over every recipient
 * the steps messaged: her texts; each of the two eligible quoters' sign-in email, card notice and
 * open-cards digest (`openBusiness`, `step4Card`, `digestSlot`); the picked business's two pick notices.
 */
async function sentinelPreRelease(j: Journey, b: Candidate, p: Page): Promise<void> {
  const inventory = sentinels.get(j);
  if (inventory === undefined) return;
  inventory.homeowner(0, j.contact, j.job, [...textsAbout(j.job, J1_TEXTS), { surface: "sms", template: "page_pick_done", subjects: [j.job, j.pick] }]);
  for (const [i, c] of j.businesses.entries()) {
    const quoter = i < 2 ? [mailTo("business_signin_link", []), cardNotice(c.id, j.job), mailTo("picks.open_cards_email", [c.id])] : [];
    inventory.business(c.id, j.job, [...quoter, ...(c.id === b.id ? [mailTo("pick_notice", [c.id, j.pick]), mailTo("pick_notice", [c.id, j.pick])] : [])]);
  }
  inventory.page("card", "business", b.id, j.job, await p.content());
  await inventory.checkpoint("pre-release", [j.job]);
}
/**
 * The messages after the press: her masked-call text, the picked business's receipt and release
 * notice, the other quoter's PICK-026 notice, and day three's license-change email to every
 * business `seedHvac` made active (the fourth is paused); then `sentinelLate`'s three.
 */
function sentinelClosing(j: Journey, inventory: Inventory): void {
  inventory.homeowner(0, j.contact, j.job, [{ surface: "sms", template: "whos_calling", subjects: [j.job, j.pick] }, ...textsAbout(j.job, ["feedback_request"])]);
  for (const [i, c] of j.businesses.entries()) {
    const picked = c.id === j.selected?.id ? [mailTo("charge_receipt", [j.pick]), mailTo("release_notice", [c.id, j.pick]), mailTo("unreachable_no_talked", [c.id, j.job, j.pick])] : [];
    const lost = i === 0 ? [mailTo("pick_lost", [c.id, j.job]), mailTo("job_no_longer_active", [c.id, j.job])] : [];
    inventory.business(c.id, j.job, [...picked, ...lost, ...(i === 3 ? [] : [mailTo("business_license_change", [c.id])])]);
  }
}
/**
 * D-7632: three messages still queued when `closingChecks` ends, so the closing checkpoint passed only if it beat the
 * senders: her feedback request after DONE (JOB-017), the picked business's 96-hour refund decision, no refund since a
 * person answered (FEE-022), and the other quoter's "no longer active" (PICK-026). Moves the app clock a minute a try until all are sent.
 */
async function sentinelLate(j: Journey): Promise<void> {
  // Let the prior minute's senders finish before moving the clock again.
  const sent = "feedback_request:sent,job_no_longer_active:sent,unreachable_no_talked:sent";
  let through = "";
  await expect.poll(async () => {
    if (through && psql(`SELECT count(*) FROM core.task WHERE kind IN ('messaging.send_due','messaging.email_due')
      AND done_at IS NULL AND dead_at IS NULL AND run_at <= '${through}'`) !== "0") return "waiting for senders";
    const actual = psql(`SELECT string_agg(template_id || ':' || status, ',' ORDER BY template_id) FROM (
      SELECT template_id, status, subject_ids FROM messaging.outbox UNION ALL SELECT template_id, status, subject_ids FROM messaging.email_outbox) m
      WHERE template_id IN ('feedback_request', 'job_no_longer_active', 'unreachable_no_talked') AND '${j.job}'::uuid = ANY(subject_ids)`);
    if (actual !== sent) through = await j.control.advanceClock(60);
    return actual;
  }, { timeout: 90_000, intervals: [1_000] }).toBe(sent);
}
/** The J1 spec's steps for the sentinel fixture, then the closing checkpoint after its closing checks. */
export async function runSentinelJourney(options: JourneyOptions): Promise<void> {
  const c = fixtureAt(options.fixtures, 0);
  const j = journey(options.page, options.control, c.phone, `${c.first} ${c.last}`, c.address);
  const inventory = new Inventory(options);
  sentinels.set(j, inventory);
  try {
    await seedHvac(j);
    await start(j, "AC blowing warm air");
    await step2Zip(j);
    await step3Questions(j);
    await step4Card(j);
    await step5Quotes(j);
    await step6Pick(j);
    await pay(j);
    await maskedCall(j);
    await dayThreeQueued(j);
    await closingChecks(j);
    sentinelClosing(j, inventory);
    // D-7125: the ROC run's license-change emails name no job; let that due work finish first.
    await dueDone(j.control, "kind IN ('businesses.license_change','licensing.daily_lists')");
    await sentinelLate(j);
    await inventory.checkpoint("closing");
  } finally {
    sentinels.delete(j);
    dropHvac(j);
  }
}
