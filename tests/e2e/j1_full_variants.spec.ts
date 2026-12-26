/// <reference types="node" />
// T852 J1 variants (docs/test-design.md section 5): TXT-002 and TXT-039 (a Spanish homeowner with
// Spanish conversations on, through the served owner switch) and D-436 TD-INT-50 ("pipe burst" and
// "AC died, 92 inside": no safety text, the urgent choice instead), with TD-PRIV-02, TD-BIZ-22/25;
// D-5836, D-5848, D-5918, D-6187, D-6333 (M07, M04), D-6575, D-6763, D-6826. Fake data only. Her
// texts are proven by the rows the app queued (body from the row or the fake carrier by MessageKey),
// never by carrier delivery. The shared steps live in ./j1_full (D-3892).
import { createDecipheriv, randomBytes, randomUUID } from "node:crypto";
import { spawn, spawnSync } from "node:child_process";
import { createInterface } from "node:readline";
import { readFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import { test, expect } from "./fixtures";
import {
  ENGLISH, MOUSE, closingChecks, dayThree, daytime, dropHvac, journey, jobOf, maskedCall, messages, notice, pay, postForm,
  seedHvac, start, step2Zip, step3Questions, step5Quotes, step6Pick, text, type Journey, type Locale,
} from "./j1_full";
import { keyedUrl, psql } from "./keyed";
import { ownerCode, signInOwner } from "./owner_session";
import { STAND_IN } from "./j2";
import { allProviderRows, captureLog, logBoundary } from "./journey_proof";
import { TWILIO_SMS_PATH } from "./twilio_signature";
import { keyedSecrets } from "./webserver";

test.setTimeout(300_000);
const BRAND = JSON.parse(readFileSync("app/core/data/brand.json", "utf8")) as { display_name: string; domain: string; es: { short_name: string } };
const REGISTRY = JSON.parse(readFileSync("app/messaging/templates/es.json", "utf8")) as Record<string, { text: string }>;
const SHORT = BRAND.es.short_name;
/** Her first text: golden line hvac_repair-08 (docs/catalog/intake_golden.yaml:35); "el", "aire" and "casa" make it read as Spanish (rules.rs reads_spanish, D-065). */
const SPANISH_FIRST = "El aire acondicionado no enfría y hace mucho calor en la casa";

function escapeRegex(value: string): string { return value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"); }
/** One exact line: literal words (any run of spaces or line breaks may vary) with each `{name}` its value, else any text. */
function fixed(words: string, values: Record<string, string>): RegExp {
  const parts = words.split(/(\{[a-z_]+\})/).map((part) => {
    const name = /^\{([a-z_]+)\}$/.exec(part)?.[1];
    if (name === undefined) return escapeRegex(part).replace(/\s+/g, "\\s+");
    return values[name] === undefined ? "[\\s\\S]+?" : escapeRegex(values[name]);
  });
  return new RegExp(`^${parts.join("").replace(/(?:\\s\+)+/g, "\\s+")}$`);
}
/** A Spanish message-registry template (app/messaging/templates/es.json), with the brand tokens filled. */
function registry(key: string, values: Record<string, string> = {}): RegExp {
  const words = REGISTRY[key]?.text;
  if (words === undefined) throw new Error(`PLAN GAP: app/messaging/templates/es.json has no Spanish template ${key}`);
  return fixed(words, { brand_short: SHORT, brand: BRAND.display_name, domain: BRAND.domain, ...values });
}

// Intake-local Spanish words, as the intake crate fixes them (zip_step.rs:43-55, photos/wording.rs TEXTS,
// docs/catalog/question_bank.yaml hvac_repair), each opening with the brand's Spanish short name.
const LOCAL: Record<string, string> = {
  zip_question: "¿Cuál es el código postal de donde es el trabajo? Lo usamos para encontrar negocios que atienden su zona.",
  photo_ask: "Una o dos fotos ayudan a los negocios a cotizar. Si no tiene foto, está bien. {asks} Mande las fotos aquí, o súbalas en su página: {link} Por favor no incluya personas, números de casa ni placas en las fotos.",
  photo_check: "Así verán su foto los negocios: {link} Revise que no muestre personas, números de casa ni placas. Responda SI para mandarla, o QUITAR para quitarla.",
};
// Her first text already says "no enfría", so the bank skips "¿Qué está pasando?" (index 1): ASKED.
const QUESTIONS: readonly (readonly [string, readonly string[]])[] = [
  ["¿Qué tipo de sistema es?", ["Aire central con unidad afuera", "Unidad paquete en el techo o el suelo", "Enfriador evaporativo (swamp cooler)", "Mini-split", "Calefactor o bomba de calor"]],
  ["¿Qué está pasando?", ["No enfría", "No calienta", "No prende", "Gotea agua", "Ruido u olor raro", "Termostato apagado o con error"]],
  ["¿Más o menos qué edad tiene el sistema?", ["Menos de 5 años", "5 a 10 años", "10 a 15 años", "Más de 15 años"]],
  ["¿Hay un código de error o una luz parpadeando?", ["Sí", "No"]],
  ["¿Algo más? La marca o el código ayudan. (Sin nombres ni teléfonos.)", []],
];
const ASKED = [QUESTIONS[0], QUESTIONS[2], QUESTIONS[3], QUESTIONS[4]];
/** The numbered prompt as the intake bank renders it: "<short>: <question> 1) <option> ... N) No sé". */
function prompt([question, options]: readonly [string, readonly string[]]): RegExp {
  const numbered = options.length === 0 ? [] : [...options, "No sé"].map((option, i) => `${String(i + 1)}) ${option}`);
  return fixed([`${SHORT}: ${question}`, ...numbered].join(" "), {});
}
/** One registry template's words after its "{brand_short}: " opening, as a pattern source to join. */
function part(key: string, values: Record<string, string>): string {
  const source = registry(key, values).source.slice(1, -1);
  const opening = `${escapeRegex(SHORT)}:\\s+`;
  if (!source.startsWith(opening)) throw new Error(`es.json ${key} does not open with the short name`);
  return source.slice(opening.length);
}
/** TXT-032, TXT-033 (quotes notify.rs cards_out_text): request_out, the quiet-hours line when the clock holds the cards, and the slow line for two businesses. */
const CARDS_OUT = new RegExp(`^${escapeRegex(SHORT)}:\\s+${part("request_out", { count: "2" })}(?:\\s+${part("request_out_held", {})})?\\s+${part("request_out_slow", { count: "2" })}$`);
/** Exact Spanish line of a queued template, with the values this journey fixes (two eligible businesses, the 30-minute card wait). */
function expected(template: string): RegExp {
  const words = LOCAL[template];
  if (words !== undefined) return fixed(`{brand_short}: ${words}`, { brand_short: SHORT, asks: "" });
  if (template === "request_out") return CARDS_OUT;
  return registry(template, { ...(template === "card_link" ? { time: "30 minutos" } : {}),
    ...(template === "coverage_count_many" ? { count: "2" } : {}) });
}

/** Her Spanish vectors for T222's locale-neutral steps; the quote and pick pages are English apart from the Terms line and the code page's headings, status lines, code hint and code buttons (D-7646, pick_code.html). */
const SPANISH: Locale = { ...ENGLISH,
  consent: registry("consent"), noConfirmation: /(?:responda|envíe)\s+(?:S[IÍ]|ACEPTO|CONFIRMO)(?![\p{L}\p{N}_])/iu,
  zipQuestion: fixed(`${SHORT}: ${LOCAL.zip_question ?? ""}`, {}),
  coverage: registry("coverage_count_many", { count: "2" }), urgency: registry("how_soon"),
  questions: [["2", prompt(QUESTIONS[0] ?? ["", []])], ["1", prompt(QUESTIONS[2] ?? ["", []])],
    ["1", prompt(QUESTIONS[3] ?? ["", []])], ["2", prompt(QUESTIONS[4] ?? ["", []])]],
  details: "Nada más", photoAsk: expected("photo_ask"), photoCheck: expected("photo_check"), photoYes: "SI",
  nameAddress: registry("name_address"), card: expected("card_link"), send: "ENVIAR", cardsOut: expected("request_out"),
  free: /Es gratis para usted\./, list: /Responda LISTA/, done: "LISTO", checkIn: expected("check_in_day3"), feedback: expected("feedback_request"),
  terms: /^Al elegir, usted acepta los Términos$/, finishHeading: /^Termine de elegir para la solicitud \d+$/, callInstead: "Llámenme con el código", called: "Le llamamos con un código de 6 dígitos",
};

/** Open the served owner switch after a real fresh factor. */
async function settings(p: Page): Promise<void> {
  await signInOwner(p, keyedUrl());
  await p.getByLabel("Code", { exact: true }).fill(await ownerCode());
  await p.getByRole("button", { name: "Check code" }).click();
  await expect(p.locator("#step-up-done")).toContainText("That worked");
  await p.goto(`${keyedUrl()}/owner/settings`);
}
/** Turn Spanish on through the served form with clearly synthetic facts, never launch approval; a refusal is a PLAN GAP. */
async function spanishOn(p: Page, at: string): Promise<void> {
  const day = at.slice(0, 10);
  const versions = await p.locator("#spanish-versions-list li").allTextContents();
  expect(versions.length).toBeGreaterThan(0);
  await p.locator("#spanish-reviewed-on").fill(day);
  await p.locator("#spanish-reviewer").fill("Synthetic test reviewer");
  await expect(p.locator("#spanish-versions")).toHaveValue(versions.join("\n"));
  await p.locator("#spanish-note-on").fill(day);
  await p.locator("#spanish-note-reference").fill("TEST-FIXTURE-ONLY");
  await p.locator("#spanish-sample").fill(`${SHORT}: Recibido. Ahora, unas preguntas.`);
  await p.getByRole("button", { name: "Turn Spanish conversations on" }).click();
  await expect(p.locator("#spanish-state"), "PLAN GAP: app/portals/templates/owner_settings.html:52-79 refused the synthetic review facts").toContainText("are on");
}
/** Put the served switch back as it was found. */
async function spanishRestore(p: Page, wasOn: boolean | undefined): Promise<void> {
  if (wasOn !== false) return;
  await settings(p);
  const off = p.getByRole("button", { name: "Turn Spanish conversations off" });
  if (await off.isVisible()) await off.click();
  await expect(p.locator("#spanish-state")).toContainText("are off");
}

/** The card is over two segments in Spanish (accents make it UCS-2), so it comes by link, never as card_shown (summary_step.rs:101-117). */
async function spanishCard(j: Journey): Promise<void> {
  await text(j, SPANISH.contact(j));
  const card = await notice(j, "card_link");
  expect(card.body).toMatch(SPANISH.card);
  const token = /: (\S+) Sale en /.exec(card.body ?? "")?.[1];
  if (!token) throw new Error("PLAN GAP: the card_link text carries no link before 'Sale en'");
  const link = new URL(token);
  expect(link.host, "her card link names the brand domain (replies.rs:831)").toBe(BRAND.domain);
  expect(link.pathname).toMatch(/^\/q\/[0-9A-Za-z_-]+$/);
  expect((await j.page.request.get(keyedUrl() + link.pathname)).status(), "her card page opens on the served app").toBe(200);
  for (const detail of [j.name, j.address, j.from]) expect((card.body ?? "").includes(detail)).toBe(false);
  expect(psql(`SELECT count(*) FROM quotes.job_card WHERE job_id='${j.job}'`)).toBe("0");
  await text(j, SPANISH.send);
  const ids = j.businesses.slice(0, 2).map((b) => b.id).sort();
  await expect.poll(() => psql(`SELECT business_id FROM quotes.job_card WHERE job_id='${j.job}' ORDER BY business_id`), { timeout: 30_000 }).toBe(ids.join("\n"));
  expect((await notice(j, "request_out")).body).toMatch(SPANISH.cardsOut);
  const extra = (await messages(j)).filter((m) => !j.seen.has(m.id));
  expect(extra.map((m) => m.template), "only card_link and request_out after the contact").toEqual([]);
}
/**
 * D-6968 (9) requires the Spanish check-in to be queued when LISTO closes the job.
 * Hold the sender's next task in this test's database. The worker claims with SKIP LOCKED,
 * so check-in, final status and email still run. The app alone writes the outbox and
 * expires the check-in. Ending psql's input rolls back the lock even if a check fails.
 */
async function spanishDayThree(j: Journey): Promise<void> {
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
    expect(Number(held.value), "the next sender is held until LISTO").toBeGreaterThan(0);
    await dayThree(j, MOUSE, SPANISH);
    await expect.poll(() => psql(`SELECT status FROM messaging.outbox
      WHERE recipient_id='${j.contact}' AND template_id='check_in_day3'`)).toBe("expired");
  } finally {
    sender.stdin.end();
    lines.close();
    expect(await closed, "the sender lock was released").toBe(0);
  }
}
/** M07: every reached text is its exact Spanish registry or intake-local line; null language metadata is no proof. */
async function spanishEvidence(j: Journey): Promise<void> {
  const rows = await messages(j);
  const asked = rows.filter((m) => m.template === "trade_question");
  expect(asked, "every question of the Spanish hvac set her first text left open").toHaveLength(ASKED.length);
  for (const [i, m] of asked.entries()) expect(m.body, `question ${String(i + 1)}`).toMatch(prompt(ASKED[i] ?? ["", []]));
  // D-4764: DONE closes the job and expires the queued day-3 check-in, dropping its body; dayThree matched its Spanish body while queued.
  expect(rows.filter((m) => m.body === null).map((m) => `${m.template}:${m.status}`), "only the expired check-in has no body").toEqual(["check_in_day3:expired"]);
  for (const m of rows.filter((row) => row.template !== "trade_question" && row.body !== null)) expect(m.body, m.template).toMatch(expected(m.template));
  const seen = new Set(rows.map((m) => m.template));
  for (const template of ["consent", "zip_question", "coverage_count_many", "how_soon", "photo_ask", "photo_check", "name_address", "card_link", "request_out", "first_quote", "check_in_day3", "feedback_request"]) {
    expect(seen.has(template), `Spanish ${template} reached`).toBe(true);
  }
  expect(seen.has("spanish_not_yet")).toBe(false);
  expect(psql(`SELECT language FROM intake.conversation WHERE id='${j.conversation}'`)).toBe("es");
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_id='${j.contact}' AND language='en'`)).toBe("0");
}

/** Initial matching business only, as intake_order_paths.spec.ts seeds it: a precondition, never a journey step. */
function candidate(category: string, kind: string, cls: string, at: string): string {
  const id = randomUUID();
  const license = `ROC${String(100000 + Math.floor(Math.random() * 899999))}`;
  // D-6981: the daily list run may insert the same (source, list_date) first; the seed then yields to it.
  psql(`INSERT INTO licensing.list_import (source,list_date,rows_recorded,rows_skipped)
    SELECT 'roc', ('${at}'::timestamptz AT TIME ZONE 'America/Phoenix')::date,0,0 WHERE NOT EXISTS (SELECT 1 FROM licensing.list_import WHERE source='roc')
    ON CONFLICT (source, list_date) DO NOTHING`);
  psql(`WITH b AS (INSERT INTO businesses.business (id,status,after_hours,created_at,status_changed_at) VALUES ('${id}','active',true,'${at}','${at}') RETURNING id),
    m AS (INSERT INTO businesses.team_member (business_id,mailbox_id,is_owner,cards_and_quotes,confirm_and_billing,added_at) SELECT id,gen_random_uuid(),true,true,true,'${at}' FROM b RETURNING id,business_id),
    es AS (INSERT INTO businesses.emergency_switch (member_id,business_id,switch_on,test_sent_at,yes_at) SELECT id,business_id,true,'${at}','${at}' FROM m),
    w AS (INSERT INTO businesses.welcome (business_id,requested_at,sent_at) SELECT id,'${at}','${at}' FROM b),
    n AS (INSERT INTO businesses.business_name (business_id,business_name,changed_at) SELECT id,'Example T852 ${id}','${at}' FROM b),
    t AS (INSERT INTO businesses.town (business_id,town) SELECT id,'lake_havasu_city' FROM b),
    c AS (INSERT INTO businesses.job_type_choice (business_id,category,job_type) SELECT id,'${category}','${kind}' FROM b),
    li AS (SELECT id,list_date FROM licensing.list_import WHERE source='roc' ORDER BY list_date DESC LIMIT 1),
    ar AS (INSERT INTO licensing.agency_record (import_id,source,list_date,license_number,class_code,status) SELECT id,'roc',list_date,'${license}','${cls}','active' FROM li)
    INSERT INTO licensing.license_check (business_id,source,license_number,list_date,status,checked_at) SELECT b.id,'roc','${license}',li.list_date,'active','${at}' FROM b,li`);
  return id;
}
/** Retire exactly the candidate this test made. */
function retire(id: string): void {
  psql(`UPDATE businesses.business SET status='removed', pause_reason=NULL, status_changed_at=now() WHERE id='${id}'`);
}
/** Her ZIP, then one coverage line (one or several eligible businesses) and the how-soon question (INT-016, INT-017, INT-030). */
async function zip(j: Journey): Promise<string> {
  await text(j, "86403");
  const fresh = (await messages(j)).filter((m) => !j.seen.has(m.id));
  fresh.forEach((m) => j.seen.add(m.id));
  const coverage = fresh.filter((m) => /^coverage_count_(one|many)$/.test(m.template));
  expect(fresh.map((m) => m.template).sort()).toEqual([coverage[0]?.template ?? "coverage", "how_soon"].sort());
  j.job = jobOf(j);
  return coverage[0]?.template ?? "";
}
/** Every stand-in charge id, paged to the end (D-5848: a variant that charges nothing asserts an expected zero). */
async function chargeIds(j: Journey): Promise<string[]> {
  const rows = await allProviderRows(async (after) => {
    const query = after === undefined ? "" : `&starting_after=${encodeURIComponent(after)}`;
    const response = await j.page.request.get(`${STAND_IN}/stripe/v1/charges?limit=100${query}`, { headers: { authorization: `Bearer sk_test_${"e2e".repeat(4)}` } });
    expect(response.status()).toBe(200);
    return await response.json() as { data: { id: string }[]; has_more: boolean };
  });
  return rows.map((row) => row.id).sort();
}
/** Her phone, decrypted from the vault with the keyed run's key (keyed.ts seal format). */
function vaultPhone(j: Journey): string {
  const bytes = Buffer.from(psql(`SELECT encode(phone,'hex') FROM privacy.contact WHERE id='${j.contact}'`), "hex");
  expect(bytes.length).toBeGreaterThan(30);
  expect(bytes.readUInt16BE(0)).toBe(1);
  const key = Buffer.from(keyedSecrets().vaultKey.split(":")[1] ?? "", "base64");
  const cipher = createDecipheriv("aes-256-gcm", key, bytes.subarray(2, 14));
  cipher.setAAD(Buffer.from(`privacy.contact|phone|${j.contact}|v1`));
  cipher.setAuthTag(bytes.subarray(-16));
  return Buffer.concat([cipher.update(bytes.subarray(14, -16)), cipher.final()]).toString("utf8");
}
/**
 * Her answer as a signed text carrying this test's own request ID, then the carrier's retry of the
 * same message (SEC-017): one inbox row, and the retry's "twilio webhook ended" repeat line is the
 * web log's non-PII marker (T955, D-6795), as j1_full.ts's DONE retry is; a fresh step logs nothing.
 */
async function tracedText(j: Journey, body: string): Promise<string> {
  const trace = randomUUID();
  const sid = `SM${randomBytes(16).toString("hex")}`;
  const form = { AccountSid: `AC${"0".repeat(32)}`, Body: body, From: j.from, MessageSid: sid, NumMedia: "0", To: "+15005550006" };
  expect((await postForm(TWILIO_SMS_PATH, form, undefined, trace)).status).toBe(200);
  expect((await postForm(TWILIO_SMS_PATH, form, undefined, trace)).status, "the carrier's retry").toBe(200);
  expect(psql(`SELECT count(*) FROM messaging.inbox WHERE message_sid='${sid}'`), "the retry is one inbox row").toBe("1");
  return `"request_id":"${trace}"`;
}
/** The four closing checks for a journey that stops at the urgent answer, each asserting positive evidence first (D-5848, D-6333 M04). */
async function closeUrgent(j: Journey, coverage: string, logs: { web: ReturnType<typeof logBoundary>; worker: ReturnType<typeof logBoundary> }, marker: string, before: string[], taskFloor: string, night: boolean): Promise<void> {
  const rows = await messages(j);
  const sent = rows.map((m) => m.template);
  // INT-006, INT-033 (emergency_count.rs:44-51, clock.rs:16-18): the answer's Arizona hour alone decides;
  // by day the choice alone, at night the count text first (this test's after-hours candidate makes the
  // count at least one), then the choice.
  // Rows queued in one transaction share created_at (0042_messaging_outbox.sql:32), so each burst is compared sorted.
  expect(sent.slice(0, 2).sort(), "the consent text and ZIP question").toEqual(["consent", "zip_question"]);
  expect(sent.slice(2, 4).sort(), "the coverage line and how-soon question").toEqual([coverage, "how_soon"].sort());
  if (night) {
    expect(sent, `urgent texts at night ${sent.join(",")}`).toHaveLength(6);
    const [choice, count] = sent.slice(4).sort();
    expect(choice, "the urgent choice").toBe("emergency_choice");
    expect(count ?? "", "the night count text").toMatch(/^night_count_(one|many)$/);
  } else {
    expect(sent.slice(4), "by day the urgent choice alone").toEqual(["emergency_choice"]);
  }
  expect(rows.every((m) => typeof m.key === "string" && m.key.length > 0), "every message has a key").toBe(true);
  expect(new Set(rows.map((m) => m.key)).size, "no duplicate message").toBe(rows.length);
  expect(psql(`SELECT count(*) FROM (SELECT template_id,recipient_id,subject_ids FROM messaging.outbox WHERE recipient_id='${j.contact}' GROUP BY 1,2,3 HAVING count(*)>1) d`)).toBe("0");
  expect(psql(`SELECT count(*) FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND action='created'`), "the creation audit row").toBe("1");
  const moves = psql(`SELECT from_status || '|' || to_status FROM jobs.status_history WHERE job_id='${j.job}' ORDER BY id`);
  expect(psql(`SELECT from_status || '|' || to_status FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND action='status_changed' ORDER BY id`), "every status change audited").toBe(moves);
  for (const table of ["payments.ledger_entry", "picks.pick", "payments.pick_intent", "quotes.job_card", "quotes.quote"]) {
    expect(psql(`SELECT count(*) FROM ${table} WHERE job_id='${j.job}'`), `no ${table} row for this job`).toBe("0");
  }
  expect(await chargeIds(j), "no stand-in charge").toEqual(before);
  expect(vaultPhone(j), "positive vault sentinel").toBe(j.from);
  const dump = spawnSync("pg_dump", [process.env.DATABASE_URL ?? "", "--data-only"], { encoding: "utf8", maxBuffer: 1 << 28 });
  expect(dump.status).toBe(0);
  const digits = (value: string): string => value.replace(/[^0-9]/g, "");
  const holds = (value: string): boolean => digits(value).includes(j.from.slice(2));
  expect(dump.stdout).toContain(j.job);
  expect(holds(dump.stdout), "no sentinel outside the vault").toBe(false);
  expect(holds(`${dump.stdout}${j.from}`), "planted control").toBe(true);
  const web = captureLog("keyed-web", logs.web, "preRelease", marker);
  for (const capture of [web, captureLog("worker", logs.worker, "preRelease", await workerMarker(taskFloor))]) {
    expect(holds(capture.text), "no sentinel in the log").toBe(false);
    expect(holds(`${capture.text}${j.from}`), "planted control").toBe(true);
  }
}
/**
 * Whether the server judged the answer at night (INT-033): the Arizona hour (UTC-7, no DST) of the
 * urgent choice row's created_at, moved onto the test clock by its offset from the database clock.
 */
async function answerNight(j: Journey): Promise<boolean> {
  const offset = Date.parse(await j.control.now()) - Number(psql("SELECT (extract(epoch FROM clock_timestamp())*1000)::bigint"));
  const created = Number(psql(`SELECT (extract(epoch FROM created_at)*1000)::bigint FROM messaging.outbox WHERE recipient_id='${j.contact}' AND template_id='emergency_choice'`));
  expect(Number.isFinite(created) && created > 0, "one urgent choice row").toBe(true);
  const arizonaHour = (new Date(created + offset).getUTCHours() + 17) % 24;
  return arizonaHour < 8 || arizonaHour >= 20;
}
/** Activity marker for the worker window: the first task finished since the floor, waited for; none is a PLAN GAP, never a narrowed vector. */
async function workerMarker(floor: string): Promise<string> {
  const first = (): string => psql(`SELECT id || '|' || kind FROM core.task WHERE id > ${floor} AND done_at IS NOT NULL ORDER BY id LIMIT 1`);
  await expect.poll(first, { timeout: 60_000, message: "PLAN GAP: no worker task finished in the window, so the worker log proves nothing" }).not.toBe("");
  const [id = "", kind = ""] = first().split("|");
  return `"task":${id},"kind":"${kind}"`;
}

for (const v of [
  { phrase: "pipe burst", from: "+19285550121", category: "plumbing_repair", kind: "leak repair", cls: "R-37" },
  { phrase: "AC died, 92 inside", from: "+19285550122", category: "hvac_repair", kind: "AC not cooling", cls: "R-39" },
]) {
  test(`D-436 TD-INT-50 ${v.phrase}: no safety text, the urgent choice`, async ({ page, control }) => {
    const j = journey(page, control, v.from, "Zelda", "20 Test Street");
    const logs = { web: logBoundary("keyed-web"), worker: logBoundary("worker") };
    const before = await chargeIds(j);
    const taskFloor = psql("SELECT coalesce(max(id),0) FROM core.task");
    // The daily ROC run records the list of the Arizona day of its last 6 a.m. (daily_lists.rs list_day) and the
    // licence read uses only the latest list (holder.rs active_classes): seed on the day `start` moves to, never
    // the evening before, or that run's new list drops this candidate's licence and the job reads not covered.
    await daytime(control);
    const id = candidate(v.category, v.kind, v.cls, await control.now());
    try {
      await start(j, v.phrase);
      const coverage = await zip(j);
      expect(psql(`SELECT count(*) FROM intake.intake_answer WHERE conversation_id='${j.conversation}' AND question_id='job_type.${v.category}'`), "the phrase reads as this trade").toBe("1");
      const marker = await tracedText(j, "1");
      await expect.poll(async () => (await messages(j)).some((m) => m.template === "emergency_choice"), { timeout: 30_000 }).toBe(true);
      const night = await answerNight(j);
      expect(psql(`SELECT count(*) FROM intake.emergency_event WHERE conversation_id='${j.conversation}'`), "no safety text").toBe("0");
      await closeUrgent(j, coverage, logs, marker, before, taskFloor, night);
    } finally { retire(id); }
  });
}

test("TXT-002 TXT-039 Spanish homeowner: served switch, every text from the Spanish template", async ({ page, control, browser }) => {
  const owner = await browser.newContext();
  const p = await owner.newPage();
  const j = journey(page, control, "+19285550120", "Zelda Marlow", "19 Test Street");
  let wasOn: boolean | undefined;
  try {
    await test.step("LIC-007 fixture businesses on the imported licences", () => seedHvac(j));
    await test.step("TXT-039 served owner switch on", async () => {
      await settings(p);
      wasOn = (await p.locator("#spanish-state").innerText()).includes("are on");
      if (!wasOn) await spanishOn(p, await control.now());
    });
    await test.step("CON-005 first consent in Spanish", () => start(j, SPANISH_FIRST, MOUSE, SPANISH));
    await test.step("INT-016/017 ZIP and eligible coverage", () => step2Zip(j, MOUSE, SPANISH));
    await test.step("INT-030/039/044 urgency, questions, signed picture", () => step3Questions(j, MOUSE, SPANISH));
    await test.step("INT-027/041 CARD-001/013 summary by link and ENVIAR", () => spanishCard(j));
    await test.step("PICK-053 TXT-016 real ordered quotes", () => step5Quotes(j, MOUSE, SPANISH));
    await test.step("PICK-016/017 Spanish Terms line, call code", () => step6Pick(j, MOUSE, SPANISH));
    await test.step("PICK-022/023 SEC-017 payment and release", () => pay(j));
    await test.step("CALL-007 person-placed masked call", () => maskedCall(j));
    await test.step("JOB-017 PICK-026 day-three LISTO", () => spanishDayThree(j));
    await test.step("TD-PRIV-02 TD-BIZ-22/25 closing evidence", () => closingChecks(j));
    await test.step("TXT-002 every text exactly Spanish", () => spanishEvidence(j));
  } finally {
    await spanishRestore(p, wasOn);
    dropHvac(j);
    await owner.close();
  }
});
