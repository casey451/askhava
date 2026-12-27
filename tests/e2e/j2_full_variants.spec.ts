/// <reference types="node" />
// T853 J2, TD-BIZ-22/25, TD-PRIV-02, W24/W26; TXT-035/036, PICK-037, LIC-019, FEE-010/012;
// D-5836, D-5848, D-5918, D-6187. Fake data only. T636 (D-6916): PICK-046's lapse, then "1 YES"
// picks the remaining quote at once, the lapse text's PICK-016 Terms line recorded (TD-PICK-27).
import { createDecipheriv, createHash, randomBytes, randomUUID } from "node:crypto";
import { spawnSync } from "node:child_process";
import { settleQuoteUpdate } from "./quote_update";
import { test, expect } from "./fixtures";
import type { Page } from "@playwright/test";
import { journey, faucet, mail, fillQuote, notice, messages, pathFrom, pickQuote, digestSlot, daytime, text, type Journey, type Candidate } from "./j2_full";
import { keyedUrl, psql, seal, blindIndex, serve } from "./keyed";
import { deliverSuccess, standInCharges, standInCode, STAND_IN, storeRocList } from "./j2";
import { ownerCode, signInOwner } from "./owner_session";
import { MOUSE, type Driver } from "./j3";
import { logBoundary, captureLog, allProviderRows } from "./journey_proof";
import { keyedSecrets } from "./webserver";

test.setTimeout(900_000); // D-6895: T851 j2_full.spec.ts allows 1,500,000; each delivered email waits up to a drain minute.
const BASE = keyedUrl();
const boundaries = new WeakMap<Journey, { logs: ReturnType<typeof logBoundary>[]; chargeIds: Set<string> }>();
interface Charge { id: string; metadata?: { pick_id?: string }; amount: number; status: string }
async function providerRows(j: Journey): Promise<Charge[]> {
  return allProviderRows(async (after) => {
    const response = await j.page.request.get(`${STAND_IN}/stripe/v1/charges?limit=100${after ? `&starting_after=${encodeURIComponent(after)}` : ""}`, { headers: { authorization: `Bearer sk_test_${"e2e".repeat(4)}` } });
    expect(response.status()).toBe(200);
    return await response.json() as { data: Charge[]; has_more: boolean };
  });
}
async function begin(j: Journey): Promise<void> {
  boundaries.set(j, { logs: [logBoundary("keyed-web"), logBoundary("worker")], chargeIds: new Set((await providerRows(j)).map((c) => c.id)) });
}
const BUSINESS_FROM = "+12025550199"; // T920 / D-6221, TESTS-6 draft.

/**
 * Forward to the card window (8 a.m.–4 p.m. Arizona, j2_full.ts cardDay) before seeding, so the
 * seeded license check (checked at `at`) stays under PICK-020's 24 hours through the journey even
 * when an earlier test in this file left the forward-only clock in the evening.
 */
async function seedTime(control: Journey["control"]): Promise<string> {
  const date = new Date(await control.now());
  const minute = ((date.getUTCHours() + 17) % 24) * 60 + date.getUTCMinutes();
  if (minute < 480 || minute >= 960) await control.advanceClock((((510 - minute + 1440) % 1440) || 1440) * 60);
  return await control.now();
}

/**
 * Fixture identity only. No job, quote, pick, session, authorization or release is seeded.
 * D-6895: the license and city entry are the fixture list's own (ROC100001; CL-100002 for the
 * handyman), so a 6 a.m. daily list run re-checks them Active (keyed.ts ownerSql); the job type is
 * ticked under its own trade, `plumbing_repair` (a handyman too, categories.yaml handyman_allowed).
 * Its phone is in the sender directory as T220's `sender_add` links it (blind index `sender-dir`).
 */
function seed(at: string, joined: string, both: boolean, phone: string, handyman = false): Candidate {
  const id = randomUUID(), mailbox = randomUUID(), member = randomUUID(), line = randomUUID();
  const email = `t853-${randomBytes(8).toString("hex")}@example.com`;
  const license = "ROC100001";
  // D-6895: letters only; a UUID's digit runs fail the public-name screen (about_us.rs screen_public_name).
  const tag = [...randomBytes(8)].map((n) => String.fromCharCode(97 + (n % 26))).join("");
  const bytes = (table: string, column: string, key: string, value: string): string => `decode('${seal(table,column,key,value).toString("hex")}','hex')`;
  storeRocList(at);
  psql(`WITH b AS (INSERT INTO businesses.business (id,status,created_at,status_changed_at) VALUES ('${id}','active','${at}','${at}') RETURNING id),
    m AS (INSERT INTO businesses.team_member (id,business_id,mailbox_id,is_owner,cards_and_quotes,confirm_and_billing,added_at) SELECT '${member}',id,'${mailbox}',true,true,true,'${at}' FROM b),
    v AS (INSERT INTO privacy.business_mailbox (id,address) VALUES ('${mailbox}',${bytes("privacy.business_mailbox","address",mailbox,email)})),
    ix AS (INSERT INTO privacy.business_mailbox_index (purpose,key_version,digest,mailbox_id) VALUES ('email',1,decode('${blindIndex("email",`business|${email}`).toString("hex")}','hex'),'${mailbox}')),
    w AS (INSERT INTO businesses.welcome (business_id,requested_at,sent_at) SELECT id,'${at}','${at}' FROM b),
    n AS (INSERT INTO businesses.business_name (business_id,business_name,changed_at) SELECT id,'Example T853 Plumbing ${tag}','${at}' FROM b),
    s AS (INSERT INTO businesses.signup (business_id,mailbox_id,code_done,match_passed,submitted_at) SELECT id,'${mailbox}',true,true,'${joined}' FROM b),
    t AS (INSERT INTO businesses.town (business_id,town) SELECT id,'lake_havasu_city' FROM b),
    c AS (INSERT INTO businesses.job_type_choice (business_id,category,job_type) SELECT id,'plumbing_repair','faucet replacement' FROM b),
    li AS (SELECT id,list_date FROM licensing.list_import WHERE source='roc' ORDER BY list_date DESC LIMIT 1)
    INSERT INTO licensing.license_check (business_id,source,license_number,list_date,status,checked_at) SELECT b.id,'roc','${license}',li.list_date,'active','${at}' FROM b,li WHERE ${handyman ? 'false' : 'true'}`);
  psql(`WITH p AS (INSERT INTO businesses.staff_phone (id,business_id,linked_by,is_main,linked_at,approved_at) VALUES ('${line}','${id}','${member}',true,'${at}','${at}') RETURNING id),
    v AS (INSERT INTO privacy.staff_phone (line_id,number) SELECT id,${bytes("privacy.staff_phone","number",line,phone)} FROM p),
    d AS (INSERT INTO messaging.sender_directory (line_id,index_version,digest,business_id) SELECT id,1,decode('${blindIndex("sender-dir", phone).toString("hex")}','hex'),'${id}' FROM p)
    INSERT INTO businesses.esign_consent (business_id,member_id,channel,wording_version,consented_at,line_id) SELECT '${id}','${member}','text','con019-v1','${at}',id FROM p`);
  psql(`INSERT INTO businesses.esign_consent (business_id,member_id,channel,wording_version,consented_at) VALUES ('${id}','${member}','email','con019-v1','${at}')`);
  psql(`INSERT INTO businesses.mailbox_check (business_id,mailbox_id,open,sent_at,window_at,verified_at) VALUES ('${id}','${mailbox}',false,'${at}','${at}','${at}')`);
  if (handyman) {
    const [city, name] = ["CL-100002", "Example Window Wash"]; // tests/fixtures/license_source/city
    psql(`UPDATE businesses.signup SET trades=ARRAY['handyman'] WHERE business_id='${id}'`);
    psql(`UPDATE businesses.business_name SET business_name='${name}',city_license_number='${city}' WHERE business_id='${id}'`);
    psql(`INSERT INTO licensing.list_import (source,list_date,rows_recorded,rows_skipped) SELECT 'city',('${at}'::timestamptz AT TIME ZONE 'America/Phoenix')::date,0,0 WHERE NOT EXISTS (SELECT 1 FROM licensing.list_import WHERE source='city') ON CONFLICT (source,list_date) DO NOTHING`);
    psql(`WITH l AS (SELECT id,list_date FROM licensing.list_import WHERE source='city' ORDER BY list_date DESC LIMIT 1)
      INSERT INTO licensing.city_license_entry (import_id,source,list_date,license_number,business_name) SELECT id,'city',list_date,'${city}','${name}' FROM l
      WHERE NOT EXISTS (SELECT 1 FROM licensing.city_license_entry e WHERE e.import_id=l.id AND e.license_number='${city}')`);
  } else {
    expect(psql(`SELECT count(*) FROM licensing.agency_record WHERE license_number='${license}' AND lower(status)='active' AND import_id=(SELECT id FROM licensing.list_import WHERE source='roc' ORDER BY list_date DESC LIMIT 1)`)).not.toBe("0");
  }
  if (both) psql(`INSERT INTO businesses.notice_channel (business_id,channel,changed_at) VALUES ('${id}','both','${at}')`);
  return { id, email, phone };
}

/** Retire only this test's initial business fixture. */
function retire(b: Candidate): void {
  psql(`UPDATE businesses.business SET status='removed',pause_reason=NULL,status_changed_at=now() WHERE id='${b.id}'`);
}

/** Fresh owner factor and real settings page. */
async function settings(p: Page): Promise<void> {
  await signInOwner(p, BASE);
  await p.getByLabel("Code", { exact: true }).fill(await ownerCode());
  await p.getByRole("button", { name: "Check code" }).click();
  await expect(p.locator("#step-up-done")).toContainText("That worked");
  await p.goto(`${BASE}/owner/settings`);
}

/** File clearly synthetic provider facts only in the isolated test DB and enable via the form. */
async function businessOn(p: Page, at: string): Promise<void> {
  if (!(await p.locator("#business-texting-state").innerText()).includes("you can turn it on")) {
    await p.locator("#business-date").fill(at.slice(0, 10));
    await p.locator("#business-reference").fill("TEST-FIXTURE-ONLY");
    await p.locator("#business-answer-text").fill("Synthetic stand-in approval for automated business texts only.");
    await p.locator("#business-yes").check();
    await p.locator("#business-campaign").fill("TEST-CAMPAIGN-ONLY");
    await p.getByRole("button", { name: "Save the provider's answer" }).click();
  }
  await p.getByRole("button", { name: "Turn business texting on" }).click();
  await expect(p.locator("#business-texting-state")).toContainText("is on");
}

/** Seed-only variants cannot use firmQuote: its private baseline and welcome proof require signup. */
async function quotePage(j: Journey, b: Candidate): Promise<void> {
  const pattern = new RegExp(`/b/a/quote/${j.job}/[0-9a-f]+`);
  const digest = await mail(j, b.email, (e) => pattern.test(e.text + e.html));
  await j.page.context().clearCookies();
  await j.page.goto(BASE + pathFrom(digest.text + " " + digest.html, pattern));
}
async function cardDelivery(j: Journey): Promise<void> {
  await begin(j);
  await faucet(j);
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  for (const b of j.businesses) {
    const card = await mail(j, b.email, (e) => /Quote by/i.test(e.subject + e.text) && new RegExp(`job ${number}\\b`, "i").test(e.subject + e.text));
    expect(card.to).toContain(b.email);
    cleanContact(j, card.text + card.html);
  }
  await digestSlot(j.control);
}
function cleanContact(j: Journey, content: string, released = false): void {
  expect(content.length).toBeGreaterThan(0);
  const [given = "", ...family] = j.name.split(" ");
  const sentinels = [j.from, j.from.slice(2), j.name, ...family, ...(released ? [] : [given, j.address])];
  const fold = (value: string): string => value.normalize("NFKC").toLowerCase().replace(/[^a-z0-9]/g, "");
  const clean = (value: string): boolean => sentinels.every((sentinel) => !fold(value).includes(fold(sentinel)));
  expect(clean(content), "sentinel outside authorized release").toBe(true);
  for (const sentinel of sentinels) expect(clean(content + sentinel), "planted sentinel must be caught").toBe(false);
}
function vaultField(j: Journey, column: "name" | "address" | "phone"): string {
  const bytes = Buffer.from(psql(`SELECT encode(${column},'hex') FROM privacy.contact WHERE id='${j.contact}'`), "hex");
  expect(bytes.length).toBeGreaterThan(30);
  expect(bytes.readUInt16BE(0)).toBe(1);
  const cipher = createDecipheriv("aes-256-gcm", Buffer.from(keyedSecrets().vaultKey.split(":")[1] ?? "", "base64"), bytes.subarray(2, 14));
  cipher.setAAD(Buffer.from(`privacy.contact|${column}|${j.contact}|v1`));
  cipher.setAuthTag(bytes.subarray(-16));
  return Buffer.concat([cipher.update(bytes.subarray(14, -16)), cipher.final()]).toString("utf8");
}
async function verifyStarts(j: Journey): Promise<string[]> {
  const response = await j.page.request.get(`${STAND_IN}/_stand_in/twilio/verify/attempts?to=${encodeURIComponent(j.from)}`);
  expect(response.status()).toBe(200);
  const { attempts } = await response.json() as { attempts: { operation: string; channel: string }[] };
  return attempts.filter((a) => a.operation === "start").map((a) => a.channel);
}
/** Use delivered digest links and the shared form and pick helpers, never insert a lifecycle row. */
async function quotePick(j: Journey, n = 1): Promise<void> {
  await cardDelivery(j);
  let latest: string | null = null;
  for (const [i, b] of j.businesses.entries()) {
    await quotePage(j, b);
    await fillQuote(j, false, `Install fixture option ${String(i + 1)}`);
    expect(psql(`SELECT format || '|' || amount_cents FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("firm|65000");
    if (i > 0) await settleQuoteUpdate(j);
    latest = (await notice(j, i === 0 ? "first_quote" : "quote_update")).body;
  }
  if (!latest) throw new Error("Missing actual quote page link");
  j.path = pathFrom(latest, /\/q\/[0-9a-f]+/);
  // D-6895: T851's pickQuote now presses "Call me with the code instead" itself (D-6816).
  const before = (await verifyStarts(j)).length;
  await pickQuote(j, n);
  expect((await verifyStarts(j)).slice(before)).toContain("call");
  const b = j.selected;
  if (!b) throw new Error("Missing picked business");
  await confirmEmail(j, b, /Accept by/i);
  expect(psql(`SELECT amount_cents FROM payments.pick_fee WHERE pick_id='${j.pick}'`)).toBe("7500");
}
async function confirmEmail(j: Journey, b: Candidate, subject: RegExp): Promise<string> {
  const pattern = new RegExp(`/b/a/confirm/${j.pick}/[0-9a-f]+`);
  const email = await mail(j, b.email, (e) => subject.test(e.subject) && pattern.test(e.text + e.html));
  expect(email.to).toContain(b.email);
  cleanContact(j, email.text + email.html);
  return pathFrom(email.text + " " + email.html, pattern);
}

/** Fixed activity marker each log must show (T851 j2_full.ts PICKED); no log line names a job (T958). */
const WEB_MARKER = '"route":"/webhooks/twilio/sms"', PICK_MARKER = '"kind":"picks.pick_made"';
/** The window's text; captureLog throws when the marker is missing, so an empty log never passes. */
function logWindow(source: "keyed-web" | "worker", start: ReturnType<typeof logBoundary>, stage: "preRelease" | "postRelease", marker: string): string {
  return captureLog(source, start, stage, marker).text;
}

/** Job moves match their audits; each pick has one `picks.picked` and one settle audit matching its status (D-2014). */
function closeAudit(j: Journey, ids: string[]): void {
  const moves = psql(`SELECT from_status || '|' || to_status FROM jobs.status_history WHERE job_id='${j.job}' ORDER BY id`);
  expect(moves).toContain("intake|open");
  expect(psql(`SELECT from_status || '|' || to_status FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND from_status IS NOT NULL ORDER BY id`)).toBe(moves);
  for (const id of ids) {
    const audits = (action: string): string => psql(`SELECT count(*) FROM ops.audit_log WHERE action='${action}' AND subject_id='${id}'`);
    const status = psql(`SELECT status FROM picks.pick WHERE id='${id}'`);
    expect(audits("picks.picked"), `picks.picked for ${status} pick`).toBe("1");
    expect(audits("picks.settled_paid"), `picks.settled_paid for ${status} pick`).toBe(status === "paid" ? "1" : "0");
    expect(audits("picks.settled_free"), `picks.settled_free for ${status} pick`).toBe(status === "free" ? "1" : "0");
  }
}

/** Ledger, intents and provider charges for the job: one $75 charge when paid, a $0 free win when free, else none. */
async function closeMoney(j: Journey, ids: string[], free: boolean, paid: boolean, chargeIds: Set<string>): Promise<void> {
  if (!free && !paid) expect(psql(`SELECT count(*) FROM payments.pick_intent WHERE job_id='${j.job}'`)).toBe("0");
  expect(psql(`SELECT coalesce(string_agg(kind || ':' || amount_cents,',' ORDER BY seq),'') FROM payments.ledger_entry WHERE job_id='${j.job}'`)).toBe(paid ? "charge:7500" : free ? "free-first-win:0" : "");
  const charges = await providerRows(j);
  const scoped = charges.filter((x) => ids.includes(x.metadata?.pick_id ?? ""));
  expect(scoped.map((x) => [x.metadata?.pick_id, x.amount, x.status])).toEqual(paid ? [[j.pick, 7500, "succeeded"]] : []);
  expect(charges.filter((c) => !chargeIds.has(c.id)).map((c) => c.id)).toEqual(scoped.map((c) => c.id));
  if (paid) expect(psql(`SELECT count(*) FROM payments.free_win WHERE job_id='${j.job}'`)).toBe("0");
}

/** The vault holds the fake contact; the dump, logs and shown card hold none of it. */
function closeScan(j: Journey, ids: string[], released: boolean, logs: ReturnType<typeof logBoundary>[]): void {
  expect(psql(`SELECT count(*) FROM privacy.contact WHERE id='${j.contact}' AND phone IS NOT NULL AND name IS NOT NULL AND address IS NOT NULL`)).toBe("1");
  expect(vaultField(j, "name")).toBe(j.name);
  expect(vaultField(j, "address")).toBe(j.address);
  expect(vaultField(j, "phone")).toBe(j.from);
  const dump = spawnSync("pg_dump", [process.env.DATABASE_URL ?? "", "--data-only"], { encoding: "utf8", maxBuffer: 1 << 28 });
  expect(dump.status).toBe(0);
  for (const sentinel of [j.from, j.from.slice(2), j.address]) expect(dump.stdout.includes(sentinel), "sentinel outside vault").toBe(false);
  expect(dump.stdout).toContain(j.job);
  cleanContact(j, dump.stdout);
  for (const [i, source] of (["keyed-web", "worker"] as const).entries()) {
    const start = logs[i];
    if (!start) throw new Error("Missing log source");
    // D-6893: a journey with no pick (LIC-019) has no fixed worker marker, so its worker log is not scanned (T958).
    const marker = source === "keyed-web" ? WEB_MARKER : ids.length > 0 ? PICK_MARKER : undefined;
    if (marker !== undefined) cleanContact(j, logWindow(source, start, released ? "postRelease" : "preRelease", marker));
  }
  cleanContact(j, psql(`SELECT card_text FROM quotes.shown_card WHERE job_id='${j.job}'`));
}

/** Per business: exact card, pick and release email counts for this job, and no contact in its emails or texts. */
async function closeMail(j: Journey, released: boolean): Promise<void> {
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  expect(number).toMatch(/^\d+$/);
  for (const b of j.businesses) {
    const picks = Number(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}' AND business_id='${b.id}'`));
    const releases = Number(psql(`SELECT count(*) FROM picks.release WHERE pick_id IN (SELECT id FROM picks.pick WHERE job_id='${j.job}' AND business_id='${b.id}')`));
    // The release email is queued at release and sent on the next drain, so wait for it before counting.
    if (releases > 0) await mail(j, b.email, (e) => new RegExp(`job ${number} is confirmed`, "i").test(e.subject + e.text));
    const emails = await j.control.sentEmails({ to: b.email });
    const count = (re: RegExp, marker: RegExp) => emails.filter((e) => re.test(e.subject + e.text) && marker.test(e.subject + e.text) && !/Reminder:/i.test(e.subject)).length;
    expect(count(new RegExp(`job ${number}\\b`, "i"), /Quote by/i), "card email count").toBe(1);
    expect(count(new RegExp(`picked your quote for job ${number}\\b`, "i"), /Accept by/i), "pick email count").toBe(picks);
    expect(count(new RegExp(`job ${number} is confirmed`, "i"), /confirmed/i), "release email count").toBe(releases);
    for (const e of emails) cleanContact(j, e.subject + e.text + e.html, released && j.selected?.id === b.id);
    const sms = await j.control.sentTexts({ to: b.phone });
    for (const m of sms) cleanContact(j, m.body);
  }
}

/** Closing check for every variant: outbox, audit, money, vault, scans and business mail. */
async function closeZero(j: Journey, free: boolean, paid = false): Promise<void> {
  const m = await messages(j);
  expect(m.length).toBeGreaterThan(0);
  expect(new Set(m.map((x) => x.key)).size).toBe(m.length);
  expect(psql(`SELECT count(*) FROM (SELECT template_id,recipient_id,subject_ids FROM messaging.outbox WHERE recipient_id='${j.contact}' GROUP BY 1,2,3 HAVING count(*)>1) d`)).toBe("0");
  const ids = psql(`SELECT id FROM picks.pick WHERE job_id='${j.job}'`).split("\n").filter(Boolean);
  const baseline = boundaries.get(j);
  if (!baseline) throw new Error("Missing variant log boundary");
  closeAudit(j, ids);
  await closeMoney(j, ids, free, paid, baseline.chargeIds);
  closeScan(j, ids, free || paid, baseline.logs);
  await closeMail(j, free || paid);
}

/** Wait for actual business SMS and pin sender, unique SIDs and absence of contact fields. */
async function bothEvidence(j: Journey, b: Candidate): Promise<void> {
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  expect(number).toMatch(/^\d+$/);
  await expect.poll(async () => (await j.control.sentTexts({ to: b.phone })).filter((m) => m.body.includes(number)).length, { timeout: 30_000 }).toBeGreaterThanOrEqual(2);
  const sms = (await j.control.sentTexts({ to: b.phone })).filter((m) => m.body.includes(number));
  expect(sms.filter((m) => m.body.includes(`job ${number}. Quote by `))).toHaveLength(1);
  expect(sms.filter((m) => m.body.includes(`picked your quote for job ${number}. Accept by `))).toHaveLength(1);
  expect(sms.every((m) => m.from === BUSINESS_FROM)).toBe(true);
  expect(new Set(sms.map((m) => m.sid)).size).toBe(sms.length);
  for (const m of sms) cleanContact(j, m.body);
}

test("TXT-035 TXT-036 business both channels, card and pick without contact", async ({ page, control, browser }) => {
  const j = journey(page, control, "+19285550123", "Zelda Juniper", "21 Test Street");
  const ctx = await browser.newContext();
  const owner = await ctx.newPage();
  const at = await seedTime(control);
  const b = seed(at, at, true, "+19285550130");
  j.businesses = [b];
  let wasOn: boolean | undefined;
  try {
    await settings(owner);
    wasOn = (await owner.locator("#business-texting-state").innerText()).includes("is on");
    if (!wasOn) await businessOn(owner, await control.now());
    await quotePick(j);
    await bothEvidence(j, b);
    await closeZero(j, false);
  } finally {
    if (wasOn === false) {
      await settings(owner);
      const off = owner.getByRole("button", { name: "Turn business texting off" });
      if (await off.isVisible()) await off.click();
      await expect(owner.locator("#business-texting-state")).toContainText("is off");
    }
    retire(b);
    await ctx.close();
  }
});

/** Advance to the worker's persisted scheduled instant, never backwards. */
async function advanceTo(j: Journey, at: string): Promise<void> {
  const seconds = Math.ceil((Date.parse(at) - Date.parse(await j.control.now())) / 1000);
  expect(Number.isFinite(seconds)).toBe(true);
  expect(seconds).toBeGreaterThanOrEqual(0);
  if (seconds > 0) await j.control.advanceClock(seconds);
}

/** Actual reminder scheduled by notice delivery, not an invented one-hour wall clock. */
async function reminder(j: Journey, b: Candidate): Promise<void> {
  await expect.poll(() => psql(`SELECT coalesce(confirm_due::text,'') FROM picks.pick WHERE id='${j.pick}'`)).not.toBe("");
  const at = psql(`SELECT min(run_at) FROM core.task WHERE kind='picks.confirm_reminder' AND payload->>'pick'='${j.pick}' AND done_at IS NULL`);
  expect(at).not.toBe("");
  const start = Number(psql(`SELECT payload->>'start' FROM core.task WHERE kind='picks.confirm_reminder' AND payload->>'pick'='${j.pick}' AND done_at IS NULL ORDER BY run_at LIMIT 1`));
  expect(Number.isFinite(start) && start > 0).toBe(true);
  // Daytime same-day run: one business hour is 3600 seconds. If the notice is near closing,
  // calculate the forward business-time difference across the 8 p.m.–8 a.m. quiet interval.
  const localHour = new Date(start * 1000 - 7 * 3600_000).getUTCHours();
  const localMinute = new Date(start * 1000 - 7 * 3600_000).getUTCMinutes();
  expect(localHour >= 8 && localHour < 20).toBe(true);
  const remaining = (20 * 60 - localHour * 60 - localMinute) * 60 - start % 60;
  const delay = remaining >= 3600 ? 3600 : 3600 + 12 * 3600;
  expect(Date.parse(at) - start * 1000).toBe(delay * 1000);
  const prior = await j.control.sentEmails({ to: b.email });
  expect(prior.some((e) => /Reminder: accept job/i.test(e.subject))).toBe(false);
  await advanceTo(j, new Date(Date.parse(at) - 1000).toISOString());
  expect((await j.control.sentEmails({ to: b.email })).some((e) => /Reminder: accept job/i.test(e.subject))).toBe(false);
  await advanceTo(j, at);
  const email = await mail(j, b.email, (e) => /Reminder: accept job/i.test(e.subject));
  expect(prior.some((e) => e.id === email.id)).toBe(false);
  expect(psql(`SELECT count(*) FROM picks.confirm_reminder WHERE pick_id='${j.pick}'`)).toBe("1");
  expect((await j.control.sentEmails({ to: b.email })).filter((e) => /Reminder: accept job/i.test(e.subject))).toHaveLength(1);
  const path = await confirmEmail(j, b, /Reminder: accept job/i);
  await paidConfirm(j, b, path);

}

test("PICK-037 misses initial email, gets first business-hour reminder and confirms", async ({ page, control }) => {
  const j = journey(page, control, "+19285550124", "Mira Hawthorn", "22 Test Street");
  const at = await seedTime(control);
  const b = seed(at, at, false, "+19285550131");
  j.businesses = [b];
  try { await quotePick(j); await reminder(j, b); } finally { retire(b); }
});

/** Use the real quote helper with only the variant price changed. */
function priceDriver(amount: string): Driver {
  return { ...MOUSE, async type(target, value) {
    await MOUSE.type(target, value === "650.00" ? amount : value);
  } };
}

test("LIC-019 W26 handyman quote at exactly $1,000 refused", async ({ page, control }) => {
  const j = journey(page, control, "+19285550126", "Lena Sorrel", "24 Test Street");
  const at = await seedTime(control);
  const b = seed(at, at, false, "+19285550135", true);
  j.businesses = [b];
  try {
    await cardDelivery(j);
    expect(psql(`SELECT handyman FROM quotes.job_card WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("t");
    await quotePage(j, b);
    const cert = page.locator('input[name="certified"]');
    // D-6650: no invisible certification field, no assertion of the rejection reason.
    const certified = await cert.isVisible();
    if (certified) {
      await expect(cert).not.toBeChecked();
      await fillQuote(j, false, "Install the supplied fixture", priceDriver("999.99"));
      expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("0");
      await cert.check();
    }
    await fillQuote(j, false, "Install the supplied fixture", priceDriver("1000.00"));
    await expect(page.getByRole("button", { name: /^Send quote for job/ })).toBeVisible();
    expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("0");
    expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
    if (certified) {
      await expect(page.getByRole("main")).toContainText("Please bring your quote under $1,000 to send it.");
      await cert.check();
      await fillQuote(j, false, "Install the supplied fixture", priceDriver("999.99"));
      expect(psql(`SELECT amount_cents FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("99999");
    }
    await closeZero(j, false);
  } finally { retire(b); }
});

/** Delivered recipient-bound Confirm, including one-use proof and wrong code. */
async function confirmReview(j: Journey, b: Candidate, path: string, free = false): Promise<void> {
  const hash = createHash("sha256").update(`action:confirm:${j.pick}:${path.split("/")[5] ?? ""}`).digest("hex");
  const unused = (): string => psql(`SELECT used_at IS NULL FROM portals.login_link l JOIN businesses.team_member m ON m.id=l.member_id WHERE l.token_sha256=decode('${hash}','hex') AND l.business_id='${b.id}' AND m.business_id='${b.id}' AND m.is_owner`);
  expect(unused()).toBe("t");
  await j.page.context().clearCookies();
  if (!free) await serve(j.page, "pm_card_visa");
  await j.page.goto(BASE + path);
  await j.page.getByRole("button", { name: /^Confirm/ }).click();
  // SEC-004, D-3562 (sign_in_lines.rs): the seeded line is the business's main phone, never "that
  // person's own phone", so the Confirm link's code goes to the sign-in address (T851 j2_full.ts).
  await expect(j.page.locator("#code-sent")).toHaveText("We emailed a code to your sign-in address. Type it below.");
  expect(unused()).toBe("t");
  const reply = await j.page.request.get(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(b.email)}`);
  expect(reply.status()).toBe(200);
  const { code } = await reply.json() as { code: string };
  expect(code).toBe(standInCode(b.email));
  await j.page.getByLabel("6-digit code").fill(code === "000000" ? "111111" : "000000");
  await j.page.getByRole("button", { name: "Continue" }).click();
  await expect(j.page.locator("#code-error")).toBeVisible();
  expect(unused()).toBe("t");
  await j.page.getByLabel("6-digit code").fill(code);
  await j.page.getByRole("button", { name: "Continue" }).click();
  expect(unused()).toBe("f");
  for (const candidate of j.businesses) {
    const emails = await j.control.sentEmails({ to: candidate.email });
    expect(emails.some((e) => /Quote by/i.test(e.subject + e.text))).toBe(true);
    for (const e of emails) cleanContact(j, e.subject + e.text + e.html);
  }
}
async function paidConfirm(j: Journey, b: Candidate, path: string): Promise<void> {
  await confirmReview(j, b, path);
  await expect(j.page.locator("#fee-line")).toContainText("$75");
  // D-6894: no save tick; every succeeding stand-in method is another spec's saved card (D-6486).
  await expect(j.page.locator("#save-card")).not.toBeChecked();
  await j.page.getByRole("button", { name: "Confirm and pay $75" }).click();
  await expect(j.page.locator("#confirm-status")).toHaveText("Payment sent. You'll get the homeowner's details as soon as Stripe confirms it.");
  expect(await deliverSuccess(j.page.request, j.pick)).toBe(200);
  expect(await deliverSuccess(j.page.request, j.pick)).toBe(200);
  await expect.poll(() => psql(`SELECT status FROM picks.pick WHERE id='${j.pick}'`)).toBe("paid");
  expect(psql(`SELECT business_id FROM picks.release WHERE pick_id='${j.pick}'`)).toBe(b.id);
  expect(await standInCharges(j.page.request, j.pick)).toEqual([7500]);
  await closeZero(j, false, true);
}
async function freeConfirm(j: Journey, b: Candidate): Promise<void> {
  await confirmReview(j, b, await confirmEmail(j, b, /Accept by/i), true);
  await expect(j.page.locator("#fee-line")).toHaveText("No fee is due for this job.");
  // T261/D-3700 confirm_pay.html: a $0 Confirm offers an optional card save, never a required card.
  await expect(j.page.locator("#card-hint")).toHaveText("You don't need a card for this one. You can save one here for next time.");
  await expect(j.page.locator("#save-card")).not.toBeChecked();
  await j.page.getByRole("button", { name: "Confirm", exact: true }).click();
  await expect.poll(() => psql(`SELECT status FROM picks.pick WHERE id='${j.pick}'`), { timeout: 30_000, message: "PLAN GAP if free Confirm needs unavailable served authorization: payments/service.rs:344" }).toBe("free");
  expect(psql(`SELECT waived_cents FROM payments.free_win WHERE business_id='${b.id}' AND job_id='${j.job}'`)).toBe("7500");
  expect(psql(`SELECT business_id || '|' || basis FROM picks.release WHERE pick_id='${j.pick}'`)).toBe(`${b.id}|no_fee`);
  await closeZero(j, true);
}

for (const v of [
  { title: "FEE-012 W24 free first win, $75 waived", name: "Xyloq Cedar", address: "25 Test Street", from: "+19285550127", phone: "+19285550133", free: true },
  { title: "FEE-010 after day 90 pays $75", name: "Mabel Vorquist", address: "26 Test Street", from: "+19285550128", phone: "+19285550134", free: false },
]) {
  test(v.title, async ({ page, control }) => {
    const j = journey(page, control, v.from, v.name, v.address);
    const launch = Date.parse("2026-01-15T07:00:00Z"); // tests/e2e/webserver.ts:171
    const day = 86400_000, joined = launch + (v.free ? 1 : 91) * day;
    expect(joined).toBeLessThanOrEqual(Date.parse(await control.now()));
    const b = seed(await seedTime(control), new Date(joined).toISOString(), false, v.phone);
    expect(Date.parse(psql(`SELECT submitted_at FROM businesses.signup WHERE business_id='${b.id}'`))).toBe(joined);
    // D-6895: FEE-010's windows as stored: launch and each sign-up trade's switch-on (free_wins.rs
    // in_free_win_window, join_date.rs); this sign-up chose no trade, so only launch applies.
    const opened = psql(`SELECT coalesce(string_agg((extract(epoch FROM c.switched_on_at)*1000)::bigint::text,','),'') FROM businesses.signup s JOIN catalog.category c ON c.code=ANY(s.trades) AND c.switched_on_at IS NOT NULL WHERE s.business_id='${b.id}'`);
    expect(opened).toBe("");
    expect(joined < launch + 90 * day).toBe(v.free);
    j.businesses = [b];
    try {
      await quotePick(j);
      expect(psql(`SELECT count(*) FROM payments.free_win WHERE business_id='${b.id}'`)).toBe("0");
      if (v.free) await freeConfirm(j, b);
      else {
        await paidConfirm(j, b, await confirmEmail(j, b, /Accept by/i));
      }
    } finally { retire(b); }
  });
}

/** The picked business's Confirm window ends unconfirmed: advance to its `picks.confirm_ends` task (PICK-019). */
async function lapseWindow(j: Journey): Promise<void> {
  await expect.poll(() => psql(`SELECT count(*) FROM core.task WHERE kind='picks.confirm_ends' AND payload->>'pick'='${j.pick}' AND done_at IS NULL`)).not.toBe("0");
  await advanceTo(j, psql(`SELECT max(run_at) FROM core.task WHERE kind='picks.confirm_ends' AND payload->>'pick'='${j.pick}' AND done_at IS NULL`));
  await j.control.advanceClock(60);
  await expect.poll(() => psql(`SELECT status FROM picks.pick WHERE id='${j.pick}'`), { timeout: 90_000 }).toBe("expired");
  await expect.poll(() => psql(`SELECT status FROM jobs.job WHERE id='${j.job}'`)).toBe("quotes_ready");
  await daytime(j.control);
}

// TD-PICK-27, PICK-046, PICK-016, PICK-015 (T636, D-6916): #2 picked on the page lapses; the lapse
// text lists #1 and ends with the Terms line, recorded with its outbox row, so "1 YES" from her own
// phone picks #1 at once: no Terms-first reply and no code.
test("PICK-046 TD-PICK-27 lapse, then 1 YES picks the remaining quote at once", async ({ page, control }) => {
  const j = journey(page, control, "+19285550129", "Quinby Ashgrove", "27 Test Street");
  const at = await seedTime(control);
  const kept = seed(at, at, false, "+19285550137"), lapsing = seed(at, at, false, "+19285550138");
  j.businesses = [kept, lapsing];
  try {
    await quotePick(j, 2);
    expect(j.selected?.id).toBe(lapsing.id);
    const lapsed = j.pick;
    await lapseWindow(j);
    const lapse = await notice(j, "pick_lapsed");
    const body = lapse.body ?? "";
    expect(body).toContain("couldn't take it this time. You still have other quotes:");
    expect(body).toMatch(/\n1\. Example T853 Plumbing [a-z]+: \$650/);
    expect(body).not.toMatch(/\n2\. /);
    expect(body).toMatch(/By picking, you agree to the Terms: [a-z.]+\/terms$/);
    expect(psql(`SELECT count(*) || '|' || min(template_version) FROM picks.terms_line WHERE job_id='${j.job}' AND outbox_id='${lapse.id}'`)).toMatch(/^1\|pick_lapsed:en:[0-9a-f]{12}$/);
    const verifies = (await verifyStarts(j)).length;
    await text(j, "1 YES");
    await expect.poll(() => psql(`SELECT coalesce(string_agg(business_id::text, ','), '') FROM picks.pick WHERE job_id='${j.job}' AND status='awaiting_confirm'`), { timeout: 30_000 }).toBe(kept.id);
    expect(psql(`SELECT status FROM picks.pick WHERE id='${lapsed}'`)).toBe("expired");
    expect((await messages(j)).filter((m) => m.template === "text_pick_terms")).toHaveLength(0);
    expect((await verifyStarts(j)).length).toBe(verifies);
  } finally { retire(kept); retire(lapsing); }
});
