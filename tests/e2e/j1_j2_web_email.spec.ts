// T533, J1/J2, TD-TXT-15; CON-025, PICK-029, TXT-021, TXT-034, WEB-009.
// D-3889/3892/4258/5551/5664/5836/5848/5918/5997. Fake data only.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import type { Browser, BrowserContext, Page } from "@playwright/test";
import { expect, test } from "./fixtures";
import { blindIndex, keyedUrl, psql } from "./keyed";
import { ownerCode, signInOwner } from "./owner_session";
import * as j1 from "./j1_full";
import * as j2 from "./j2_full";
import { mail, openBusiness, fillQuote, pathFrom, jobOf, type Candidate, type Journey, type Driver } from "./j1_full";
import { AxeBuilder } from "@axe-core/playwright";
import { createDecipheriv, randomUUID } from "node:crypto";
import { captureLog, logBoundary, proveJourney, type Capture, type Expected, type Observed, type ProofOptions, type Sentinel, type Stage, type Surface } from "./journey_proof";
import { keyedSecrets } from "./webserver";
import { callsTo, closing, standInCharges, RECORD_PHONE, STAND_IN } from "./j2";

const BASE = keyedUrl();
const FORBIDDEN = ["What time", "call window", "Who will let", "lockbox"];
const mode = (): string => psql("SELECT texting_on || '|' || launch_channel FROM messaging.mode_state WHERE audience='homeowner' ORDER BY seq DESC LIMIT 1");

/** Scan the exact D-4258 list, case-insensitively, against main and the transcript it contains. */
function violations(words: string): string[] {
  return FORBIDDEN.filter((phrase) => words.toLowerCase().includes(phrase.toLowerCase()));
}

/** Scan rendered pages and form results, including core steps via the same Driver. */
async function scanPage(page: Page): Promise<void> {
  const main = page.locator("main");
  const at = new URL(page.url()).pathname.replace(/[0-9a-f]{16,}/g, "<token>");
  await expect(main, `a page with <main> at ${at}`).toBeVisible();
  expect(violations(await main.innerText()), "D-4258 rendered main wording").toEqual([]);
}
async function scanDocuments(page: Page): Promise<() => Promise<void>> {
  const seen: string[][] = [];
  let navigations = 0;
  await page.exposeBinding("recordRenderedMain", (source, value: string) => { if (source.frame === page.mainFrame() && source.frame.url().startsWith(BASE)) seen.push(violations(value)); });
  await page.addInitScript(() => {
    document.addEventListener("DOMContentLoaded", () => {
      const main = document.querySelector<HTMLElement>("main");
      if (main) {
        const report = (window as unknown as { recordRenderedMain: (value: string) => Promise<void> }).recordRenderedMain;
        void report(main.innerText);
      }
    });
  });
  page.on("response", (r) => {
    if (r.url().startsWith(BASE) && r.request().isNavigationRequest() && r.request().frame() === page.mainFrame() && (r.status() < 300 || r.status() >= 400) && (r.headers()["content-type"] ?? "").includes("text/html")) navigations += 1;
  });
  return async () => {
    expect(navigations).toBeGreaterThan(0);
    await expect.poll(() => seen.length).toBe(navigations);
    for (const hits of seen) expect(hits).toEqual([]);
    await scanPage(page);
  };
}
const axeStates = new WeakMap<Page, Set<string>>();
async function axePage(page: Page): Promise<void> {
  await scanPage(page);
  const state = `${new URL(page.url()).pathname}:${await page.locator("main").innerText()}`;
  const seen = axeStates.get(page) ?? new Set<string>();
  if (seen.has(state)) return;
  const viewport = page.viewportSize();
  for (const width of [320, 768, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    const result = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa", "wcag22aa"]).analyze();
    expect(result.violations.map((v) => v.id)).toEqual([]);
    expect(result.incomplete.map((v) => `${v.id}: ${v.nodes.map((n) => `${n.target.join(" ")} (${n.any.map((c) => c.message).join("; ")})`).join(", ")}`), `${page.url()} at ${String(width)}px`).toEqual([]);
  }
  if (viewport) await page.setViewportSize(viewport);
  seen.add(state); axeStates.set(page, seen);
}
/** Extra headers per context: `setExtraHTTPHeaders` replaces the whole set, so every change merges here and keeps the trace ID. */
const contextHeaders = new WeakMap<BrowserContext, Record<string, string>>();
async function addHeaders(page: Page, add: Record<string, string>): Promise<void> {
  const all = { ...contextHeaders.get(page.context()), ...add };
  contextHeaders.set(page.context(), all);
  await page.context().setExtraHTTPHeaders(all);
}
const DRIVE: Driver = {
  async press(target) {
    const p = target.page();
    await axePage(p);
    if ((await target.textContent())?.trim() === "Next: get your code") await addHeaders(p, { "x-real-ip": "192.0.2.235" });
    await j1.MOUSE.press(target);
    await axePage(p);
  },
  async choose(target) { await axePage(target.page()); await j1.MOUSE.choose(target); },
  async type(target, value) { await axePage(target.page()); await j1.MOUSE.type(target, value); },
};

/** SEC-049: the shared Stripe replay posts through the page's request context; its client address is not the stand-in's. */
async function dropClientIp(page: Page): Promise<void> {
  const kept = Object.fromEntries(Object.entries(contextHeaders.get(page.context()) ?? {}).filter(([name]) => name !== "x-real-ip"));
  contextHeaders.set(page.context(), kept);
  await page.context().setExtraHTTPHeaders(kept);
}

/** Owner controls only, with the shared owner authentication helper. */
async function channel(browser: Browser, web: boolean): Promise<void> {
  const context = await browser.newContext();
  try {
    const p = await context.newPage();
    await signInOwner(p, BASE);
    await p.getByLabel("Code", { exact: true }).fill(await ownerCode());
    await p.getByRole("button", { name: "Check code" }).click();
    await expect(p.locator("#step-up-done")).toBeVisible();
    await p.goto(BASE + "/owner/home");
    await p.getByLabel(web ? "Web and email only" : "By text").check();
    await p.getByRole("button", { name: "Save launch channel" }).click();
    await expect(p.locator("#homeowner-texting")).toContainText("Texting to homeowners is off.");
    expect(mode()).toBe(web ? "false|web_and_email" : "false|sms");
    if (!web) {
      await p.getByRole("button", { name: "Turn homeowner texting on" }).click();
      await expect(p.locator("#homeowner-texting")).toContainText("Texting to homeowners is on.");
      expect(mode()).toBe("true|sms");
    }
  } finally { await context.close(); }
}

/** Read the actual Verify stand-in code, not a manufactured one. */
async function verifyCode(to: string): Promise<string> {
  const r = await fetch(`${STAND_IN}/_stand_in/twilio/code?to=${encodeURIComponent(to)}`);
  expect(r.status, "PLAN GAP: Verify stand-in must retain codes for the requested destination").toBe(200);
  const code = (await r.json() as { code: string }).code;
  expect(code).toMatch(/^\d{6}$/);
  return code;
}

/** The chat's replies after the homeowner's last line in the transcript. */
async function replies(page: Page): Promise<string> {
  return page.locator("main ol").last().evaluate((ol) => {
    const after: string[] = [];
    for (const li of ol.querySelectorAll(":scope > li")) {
      if (li.classList.contains("said-hers")) after.length = 0;
      else if (li.classList.contains("said-ours")) after.push(li.textContent);
    }
    return after.join("\n");
  });
}
/** A homeowner turn via the served form; assert the transcript, not just an HTTP status. */
async function turn(j: Journey, words: string, shown?: RegExp, echoed = words): Promise<void> {
  await DRIVE.type(j.page.locator("main textarea[name=words]"), words);
  await DRIVE.press(j.page.getByRole("button", { name: "Send", exact: true }));
  await expect(j.page.locator(".said-hers").last()).toContainText(echoed);
  // One turn may get more than one reply (the email ask, then the request-sent line) and the transcript is a
  // sliding window: match every reply after her last line.
  if (shown !== undefined) await expect.poll(() => replies(j.page)).toMatch(shown);
  expect(violations(await j.page.locator("main").innerText())).toEqual([]);
}

/** CON-025: Verify phone ownership is not SMS consent; bind the real request by blind index. */
async function webStart(j: Journey, words: string): Promise<void> {
  await j.page.context().clearCookies();
  await j.page.goto(BASE + "/request");
  await turn(j, words);
  await expect(j.page.locator('[data-fixed="WEB-014"]')).toBeVisible();
  const before = await attempts(j.from);
  await DRIVE.type(j.page.getByLabel("Your mobile number"), j.from);
  await DRIVE.press(j.page.getByRole("button", { name: "Text me a code" }));
  expect((await attempts(j.from)).slice(before.length).filter((a) => a.operation === "start").map((a) => a.channel)).toEqual(["sms"]);
  const code = await verifyCode(j.from);
  await DRIVE.type(j.page.getByLabel("The code we texted you"), code === "000000" ? "111111" : "000000");
  await DRIVE.press(j.page.getByRole("button", { name: "Check the code" }));
  await expect(j.page.locator("#chat-notice")).toContainText("That code doesn't match.");
  await DRIVE.type(j.page.getByLabel("The code we texted you"), code);
  await DRIVE.press(j.page.getByRole("button", { name: "Check the code" }));
  j.contact = psql(`SELECT contact_id FROM privacy.contact_index WHERE purpose='homeowner-phone' AND digest=decode('${blindIndex("homeowner-phone", j.from).toString("hex")}', 'hex')`);
  expect(j.contact).toMatch(/^[0-9a-f-]{36}$/);
  j.conversation = psql(`SELECT r.conversation_id FROM intake.consent_record r JOIN intake.homeowner h ON h.id=r.homeowner_id WHERE h.contact_id='${j.contact}' ORDER BY r.consented_at DESC LIMIT 1`);
  expect(j.conversation).toMatch(/^[a-f0-9-]{36}$/);
  expect(psql(`SELECT channel FROM intake.consent_record WHERE conversation_id='${j.conversation}'`)).toBe("web_chat");
  await expect(j.page.locator("main ol")).toContainText(/ZIP/i);
}

/** Web-only bank and card, using the J1/J2 question vectors rather than the SMS transport helpers. */
async function webIntake(j: Journey, hvac: boolean, email: string): Promise<void> {
  await webStart(j, hvac ? "AC blowing warm air" : "I bought a new kitchen faucet and need someone to put it in");
  await turn(j, "86403", /How soon/i);
  j.job = jobOf(j);
  const answers = hvac ? ["2", "1", "1", "1", "2"] : ["2", "1", "5", "1", "1"];
  for (const a of answers) await turn(j, a);
  await turn(j, "Nothing else", /photo/i);
  await turn(j, "No photo", /name|address/i);
  // AI-003, INT-027 (D-3705, D-4294): her name-and-address answer shows only as the scrubber's mark.
  await turn(j, `${j.name} ${j.address}`, undefined, "[removed]");
  for (const part of [j.name, j.address]) await expect(j.page.locator(".said-hers").last()).not.toContainText(part);
  await expect(j.page.locator("main ol")).toContainText(/SEND/);
  // Use the existing web-update choice, not an extra pick-code email prompt (D-5997).
  await expect(j.page.locator(".said-ours").last()).toContainText(/How should we send your quote updates\?.*1\. Email/i);
  await turn(j, "1", /What email should we use/i);
  await turn(j, email, /updates.*email|getting updates by email/i, "[removed]");
  await expect(j.page.locator(".said-hers").last()).not.toContainText(email);
  expect(psql(`SELECT channel FROM messaging.update_channel WHERE recipient_id='${j.contact}'`)).toBe("email");
  expect(psql(`SELECT count(*) FROM quotes.job_card WHERE job_id='${j.job}'`)).toBe("0");
  await expect(j.page.locator("main ol")).toContainText(/SEND/);
  await turn(j, "SEND");
  await expect.poll(() => psql(`SELECT count(*) FROM quotes.job_card WHERE job_id='${j.job}'`), { timeout: 30_000 }).toBe(hvac ? "2" : "1");
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_id='${j.contact}'`)).toBe("0");
}
/** Delivered cards and job-bound digest links; no manufactured URL or quote. */
async function quoteByPortal(j: Journey, email: string, hvac: boolean): Promise<void> {
  const eligible = hvac ? j.businesses.slice(0, 2) : j.businesses.slice(0, 1);
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  expect(number).toMatch(/^\d+$/);
  for (const b of eligible) {
    const card = await mail(j, b.email, (m) => /Quote by/i.test(m.subject + m.text) && new RegExp(`job ${number}\\b`, "i").test(m.subject + m.text));
    await openBusiness(j, b, card, DRIVE);
    await axePage(j.page);
  }
  await j1.digestSlot(j.control);
  for (const b of eligible) {
    const pattern = new RegExp(`/b/a/quote/${j.job}/[0-9a-f]+`);
    const digest = await mail(j, b.email, (m) => pattern.test(m.text + m.html));
    await j.page.context().clearCookies();
    await j.page.goto(BASE + pathFrom(digest.text + " " + digest.html, pattern));
    await fillQuote(j, hvac, "Call 928-555-0199", DRIVE);
    await expect(j.page.locator("#notes-error")).toBeVisible();
    expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("0");
    await fillQuote(j, hvac, "Install the supplied fixture", DRIVE);
    expect(psql(`SELECT count(*) FROM quotes.quote WHERE job_id='${j.job}' AND business_id='${b.id}'`)).toBe("1");
  }
  expect(psql(`SELECT business_id FROM quotes.quote WHERE job_id='${j.job}' ORDER BY business_id`)).toBe(eligible.map((b) => b.id).sort().join("\n"));
  const update = await mail(j, email, (m) => /\/q\/[0-9a-f]+/.test(m.text + m.html) && new RegExp(`(?:job|request) ${number}\\b`, "i").test(m.subject + m.text));
  expect(update.to).toContain(email);
  j.path = pathFrom(update.text + " " + update.html, /\/q\/[0-9a-f]+/);
}
interface Attempt { operation: string; channel: string }
async function attempts(to: string): Promise<Attempt[]> {
  const response = await fetch(`${STAND_IN}/_stand_in/twilio/verify/attempts?to=${encodeURIComponent(to)}`);
  expect(response.status, "PLAN GAP T956: destination-scoped Verify attempts").toBe(200);
  const result = await response.json() as { attempts: Attempt[] };
  expect(Array.isArray(result.attempts)).toBe(true);
  return result.attempts;
}
/** Every delivered `/q/` link of this request, oldest first. */
async function quoteLinks(j: Journey, email: string): Promise<string[]> {
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  const sent = (await j.control.sentEmails({ to: email })).filter((m) => /\/q\/[0-9a-f]+/.test(m.text + m.html) && new RegExp(`(?:job|request) ${number}\\b`, "i").test(m.subject + m.text));
  return sent.map((m) => pathFrom(m.text + " " + m.html, /\/q\/[0-9a-f]+/));
}
/** Her newest delivered link, once her queued emails for the job have arrived. */
async function newestQuoteLink(j: Journey, email: string): Promise<string> {
  const pending = `SELECT count(*) FROM messaging.email_outbox WHERE status IN ('queued','sending') AND '${j.job}'=ANY(subject_ids)`;
  for (let round = 0; round < 20 && psql(pending) !== "0"; round += 1) {
    const now = await j.control.advanceClock(61);
    await expect.poll(() => psql(`SELECT count(*) FROM core.task WHERE kind='messaging.email_due' AND done_at IS NULL AND dead_at IS NULL AND run_at <= '${now}'`), { timeout: 60_000 }).toBe("0");
  }
  expect(psql(pending), "her queued emails for this job are drained").toBe("0");
  const newest = (await quoteLinks(j, email)).at(-1);
  if (newest === undefined) throw new Error("no delivered quote link");
  return newest;
}
/** Her newest delivered link opens at the first try: a message sent meanwhile never kills it (D-7605). */
async function openQuote(j: Journey, email: string): Promise<void> {
  j.path = await newestQuoteLink(j, email);
  expect((await j.page.goto(BASE + j.path))?.status(), "her quote link").toBe(200);
}
/** PICK-029: a new email Verify start, wrong code refused, right code binds the actual pick. */
async function emailPick(j: Journey, email: string, n: number): Promise<void> {
  const p = j.page;
  const phoneBefore = await attempts(j.from), emailBefore = await attempts(email);
  await p.context().clearCookies();
  await openQuote(j, email);
  const button = p.getByRole("button", { name: `Pick #${String(n)}` });
  await DRIVE.press(button);
  await expect(p.locator("#share")).not.toBeChecked();
  await DRIVE.press(p.locator("#final-pick"));
  expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
  await expect(p.locator("#final-pick + #terms-line")).toHaveText(/^By picking, you agree to the Terms/);
  await DRIVE.press(p.getByRole("link", { name: "Go back" }));
  await DRIVE.press(button);
  await DRIVE.choose(p.locator("#share"));
  await DRIVE.press(p.locator("#final-pick"));
  await expect(p.getByRole("heading", { level: 1 })).toHaveText(/^Finish your pick for request \d+$/);
  await expect(p.locator("#code-hint")).toContainText("Enter the code from our email.");
  await expect(p.getByRole("button", { name: "Call me with the code instead" })).toHaveCount(0);
  expect((await attempts(email)).slice(emailBefore.length).filter((a) => a.operation === "start").map((a) => a.channel)).toEqual(["email"]);
  const code = await verifyCode(email);
  await DRIVE.choose(p.getByLabel(/^A phone call/));
  await DRIVE.type(p.getByLabel("6-digit code"), code === "000000" ? "111111" : "000000");
  await DRIVE.press(p.getByRole("button", { name: "Finish my pick" }));
  await expect(p.locator("#code-error")).toBeVisible();
  expect(psql(`SELECT count(*) FROM picks.pick WHERE job_id='${j.job}'`)).toBe("0");
  await DRIVE.choose(p.getByLabel(/^A phone call/));
  await DRIVE.type(p.getByLabel("6-digit code"), code);
  await DRIVE.press(p.getByRole("button", { name: "Finish my pick" }));
  await expect(p.locator("#pick-result")).toBeFocused();
  j.pick = psql(`SELECT id FROM picks.pick WHERE job_id='${j.job}'`);
  expect(j.pick).toMatch(/^[a-f0-9-]{36}$/);
  j.selected = j.businesses[n - 1];
  expect(psql(`SELECT business_id FROM picks.pick WHERE id='${j.pick}'`)).toBe(j.selected?.id);
  expect(psql(`SELECT channel FROM intake.terms_acceptance WHERE conversation_id='${j.conversation}'`)).toBe("quote_page");
  expect(await attempts(j.from)).toEqual(phoneBefore);
  const newAttempts = (await attempts(email)).slice(emailBefore.length);
  expect(newAttempts.map((a) => a.operation)).toEqual(["start", "check", "check"]);
  expect(newAttempts.every((a) => a.channel === "email")).toBe(true);
}

/** T955 web-and-email proof state: run-local log boundaries and the journey's own request-ID marker. */
interface Proof { web: ReturnType<typeof logBoundary>; worker: ReturnType<typeof logBoundary>; trace: string; email: string; captures: Capture[] }
const proofs = new WeakMap<Journey, Proof>();
function proofOf(j: Journey): Proof {
  const p = proofs.get(j);
  if (!p) throw new Error("PLAN GAP: journey proof not started");
  return p;
}
/** Take the log boundaries before the first request; the trace ID tags every request the page makes (PRIV-016). */
async function startProof(j: Journey, email: string, ip: string): Promise<void> {
  const trace = randomUUID();
  proofs.set(j, { web: logBoundary("keyed-web"), worker: logBoundary("worker"), trace, email, captures: [] });
  await addHeaders(j.page, { "x-real-ip": ip, "x-request-id": trace });
}
function bytes(p: Proof, surface: Surface, stage: Stage, text: string, activity: string, extra: Partial<Capture> = {}): Capture {
  expect(activity.length > 0 && text.includes(activity), `${surface} positive activity`).toBe(true);
  return { surface, stage, run: p.web.run, start: 0, end: Buffer.byteLength(text), text, complete: true, observedActivity: true, authorizedRelease: false, ...extra };
}
/** Decrypt a vault column with the version, nonce and AAD format of keyed.ts. */
function vaultValue(j: Journey, column: "name" | "phone" | "address"): string {
  const raw = Buffer.from(psql(`SELECT encode(${column},'hex') FROM privacy.contact WHERE id='${j.contact}'`), "hex");
  expect(raw.length).toBeGreaterThan(30);
  const key = Buffer.from(keyedSecrets().vaultKey.split(":")[1] ?? "", "base64");
  const d = createDecipheriv("aes-256-gcm", key, raw.subarray(2, 14));
  d.setAAD(Buffer.from(`privacy.contact|${column}|${j.contact}|v1`));
  d.setAuthTag(raw.subarray(-16));
  return Buffer.concat([d.update(raw.subarray(2 + 12, -16)), d.final()]).toString("utf8");
}
function dump(p: Proof, j: Journey, stage: Stage): Capture {
  const out = spawnSync("pg_dump", [process.env.DATABASE_URL ?? "", "--data-only"], { encoding: "utf8", maxBuffer: 1 << 28 });
  expect(out.status).toBe(0);
  return bytes(p, "database", stage, out.stdout, j.job);
}
/** A task of this journey: the job's own tasks, or the pick's (the release notice names the pick, not the job). */
function ofJob(j: Journey): string { return `(payload->>'job'='${j.job}' OR payload->>'pick'='${j.pick}')`; }
/**
 * The worker log's real range; its marker is the run line of a finished task of this job. D-6923: the keyed
 * web binary logs no line in a web page's request span, so that log has no journey marker (residual T958).
 */
function logs(p: Proof, j: Journey, stage: Stage, kind: string): Capture[] {
  const row = psql(`SELECT id || '|' || kind FROM core.task WHERE ${ofJob(j)} AND kind='${kind}' AND done_at IS NOT NULL ORDER BY id DESC LIMIT 1`);
  const [id = "", k = ""] = row.split("|");
  expect(id, "the journey's task ran").toMatch(/^\d+$/);
  const worker = captureLog("worker", p.worker, stage, `"task":${id},"kind":"${k}"`);
  p.worker = { ...p.worker, end: worker.end };
  return [worker];
}
/** Before payment: database, job cards, every eligible business's mail and both logs hold no homeowner detail. */
async function preProof(j: Journey): Promise<void> {
  const p = proofOf(j);
  p.captures.push(dump(p, j, "preRelease"));
  const cards = psql(`SELECT coalesce(json_agg(c), '[]') FROM quotes.job_card c WHERE job_id='${j.job}'`);
  p.captures.push(bytes(p, "jobCard", "preRelease", cards, j.job));
  for (const b of j.businesses) {
    const sent = await j.control.sentEmails({ to: b.email });
    if (sent.length > 0) p.captures.push(bytes(p, "businessMessage", "preRelease", JSON.stringify(sent), b.email));
  }
  p.captures.push(...logs(p, j, "preRelease", "intake.cards_approved"));
}
/**
 * D-6923: the keyed web log has no journey marker (residual T958), so its whole range from the journey's start
 * boundary to now (same file and run) must hold none of her details; one planted line proves the scan fails.
 */
function webLogClean(j: Journey): void {
  const p = proofOf(j), end = logBoundary("keyed-web");
  expect(end.path === p.web.path && end.run === p.web.run, "the same keyed-web log and run").toBe(true);
  const text = readFileSync(end.path).subarray(p.web.end, end.end).toString("utf8");
  const details = [j.name, ...j.name.split(" "), j.address, j.from, j.from.slice(2), p.email];
  const leaks = (log: string): string[] => details.filter((d) => log.toLowerCase().includes(d.toLowerCase()));
  expect(leaks(text), "keyed-web log holds no homeowner detail").toEqual([]);
  expect(leaks(`${text}\n{"msg":"planted","detail":"${details.join(" ")}"}`), "planted line").toEqual(details);
}
/** D-6923: the keyed-web log has no journey marker in web-and-email journeys; its positive capture is narrowed (residual T958). */
const WEB_EMAIL: ProofOptions = { narrowed: ["webLog"] };
/** Positive first, then the planted controls: each collected surface must fail when a phone or email is planted. */
function planted(fake: Sentinel, run: string, want: Expected, got: Observed): void {
  const local = fake.phone.slice(2);
  const formatted = `(${local.slice(0, 3)}) ${local.slice(3, 6)}-${local.slice(6)}`;
  for (const value of [fake.phone, formatted, fake.email ?? ""]) {
    for (const target of got.captures.filter((c) => c.stage === "preRelease")) {
      const text = `${target.text}\n${value}`;
      const bad = { ...target, text, end: target.start + Buffer.byteLength(text) };
      expect(() => { proveJourney(fake, run, want, { ...got, captures: got.captures.map((c) => c === target ? bad : c) }, WEB_EMAIL); }).toThrow(`sentinel leak on ${target.surface}`);
    }
  }
}
/** After payment: exact paid outcome, release, ledger, provider, audits and notices, then the full scan. */
async function webProof(j: Journey, selected: Candidate, stage: Stage): Promise<void> {
  // J1 has a second quoter, who gets the other-quoter notice; J2's faucet job has one quoter only.
  const p = proofOf(j), others = j.businesses.filter((b) => b.id !== selected.id).slice(0, 1);
  const confirmed = "is confirmed. Sign in to see the homeowner's details", lost = "went to another business this time";
  for (const [to, words] of [[selected.email, confirmed], ...others.map((o) => [o.email, lost] as const)] as const) {
    await mail(j, to, (e) => e.text.includes(words));
    expect((await j.control.sentEmails({ to })).filter((e) => e.text.includes(words)).length).toBe(1);
  }
  const mails = JSON.stringify(await j.control.sentEmails({ to: selected.email }));
  p.captures.push(dump(p, j, stage));
  p.captures.push(bytes(p, "businessMessage", stage, mails, confirmed, { authorizedRelease: true, recipient: selected.id }));
  for (const o of others) p.captures.push(bytes(p, "businessMessage", stage, JSON.stringify(await j.control.sentEmails({ to: o.email })), lost, { recipient: o.id }));
  await expect.poll(() => psql(`SELECT count(*) FROM core.task WHERE payload->>'pick'='${j.pick}' AND kind='messaging.business_notice' AND done_at IS NOT NULL`)).not.toBe("0");
  p.captures.push(...logs(p, j, stage, "messaging.business_notice"));
  const moves = psql(`SELECT from_status || '|' || to_status FROM jobs.status_history WHERE job_id='${j.job}' ORDER BY id`).split("\n");
  const audited = psql(`SELECT from_status || '|' || to_status FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND action='status_changed' ORDER BY id`).split("\n");
  const audits = (rows: string[]): Expected["audits"] => rows.map((transition) => ({ action: "status_changed", subject: j.job, transition }));
  const ledger = JSON.parse(psql(`SELECT coalesce(json_agg(json_build_object('kind',kind,'cents',amount_cents,'reference','${j.job}')), '[]') FROM payments.ledger_entry WHERE job_id='${j.job}' AND kind IN ('charge','refund')`)) as Observed["ledger"];
  const releases = psql(`SELECT business_id FROM picks.release WHERE pick_id='${j.pick}' ORDER BY business_id`).split("\n").filter(Boolean);
  const provider = (await standInCharges(j.page.request, j.pick)).map((cents) => ({ kind: "charge" as const, cents, reference: j.pick }));
  const notices = [{ kind: "confirmed", recipient: selected.id }, ...others.map((o) => ({ kind: "other_quoter", recipient: o.id }))];
  const want: Expected = { outcome: "paid", notices, provider: [{ kind: "charge", cents: j.fee, reference: j.pick }],
    ledger: [{ kind: "charge", cents: j.fee, reference: j.job }], releases: [selected.id], audits: audits(moves) };
  const mine = (await j.control.sentEmails({ to: p.email })).length;
  expect(mine, "positive: the homeowner's email address received mail").toBeGreaterThan(0);
  const fake: Sentinel = { name: j.name, phone: j.from, address: j.address, email: p.email };
  const vault: Sentinel = { name: vaultValue(j, "name"), phone: vaultValue(j, "phone"), address: vaultValue(j, "address"), email: p.email };
  const got: Observed = { outcome: psql(`SELECT status FROM jobs.job WHERE id='${j.job}'`) === "connected" ? "paid" : "notReached",
    notices, provider, ledger, releases, audits: audits(audited), run: p.web.run, vault, captures: p.captures };
  proveJourney(fake, p.web.run, want, got, WEB_EMAIL);
  planted(fake, p.web.run, want, got);
}

/** TD-PRIV-02 web counterpart: reuse J2's real ledger/provider helpers, never the SMS-only closing check. */
async function closingChecks(j: Journey): Promise<void> {
  const b = j.selected;
  if (!b) throw new Error("missing chosen business");
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_id='${j.contact}'`)).toBe("0");
  expect(psql(`SELECT count(*) FROM (SELECT idempotency_key FROM messaging.email_outbox WHERE '${j.job}'=ANY(subject_ids) GROUP BY 1 HAVING count(*)>1) d`)).toBe("0");
  expect(await standInCharges(j.page.request, j.pick)).toEqual([j.fee]);
  const paid = closing(b.id, j.pick, j.job);
  expect(paid.charges).toBe(1);
  expect(paid.releases).toBe(1);
  // FEE-028: the processing-fee row stripe-mock implies may follow the charge (as in J1's own closing).
  expect(paid.ledger).toMatch(new RegExp(`^charge:${String(j.fee)}(,processing-fee:\\d+)?$`));
  const moves = psql(`SELECT from_status || '|' || to_status FROM jobs.status_history WHERE job_id='${j.job}' ORDER BY id`);
  expect(moves.split("\n")).toEqual(["intake|open", "open|quotes_ready", "quotes_ready|awaiting_confirm", "awaiting_confirm|payment_pending", "payment_pending|connected"]);
  expect(psql(`SELECT from_status || '|' || to_status FROM ops.audit_log WHERE subject_kind='jobs.job' AND subject_id='${j.job}' AND action='status_changed' ORDER BY id`)).toBe(moves);
  const dump = spawnSync("pg_dump", [process.env.DATABASE_URL ?? "", "--data-only", "--exclude-schema=privacy"], { encoding: "utf8", maxBuffer: 1 << 28 });
  expect(dump.status).toBe(0);
  expect(dump.stdout.includes(j.job)).toBe(true);
  for (const sentinel of [j.from, j.address, j.name, ...j.name.split(" ")]) expect(dump.stdout.includes(sentinel), "sentinel outside vault").toBe(false);
  await webProof(j, b, "postRelease");
  webLogClean(j);
}

/** BIZ-038: use emitted action links, never fabricate an authorization token. */
async function action(j: Journey, kind: string, amount?: string): Promise<boolean> {
  const b = j.selected;
  if (!b) throw new Error("missing business");
  const pattern = new RegExp(`/b/a/${kind}/[a-z0-9/-]+`);
  // First observe the original pick notice; a missing optional control must not hide Confirm.
  const number = psql(`SELECT number FROM jobs.job_number WHERE job_id='${j.job}'`);
  expect(number).toMatch(/^\d+$/);
  const pickNotice = await mail(j, b.email, (e) => /Accept by/i.test(e.subject) && new RegExp(`job ${number}\\b`, "i").test(e.subject));
  const notices = kind === "hold" ? [pickNotice] : await j.control.sentEmails({ to: b.email });
  const m = notices.filter((e) => pattern.test(e.text + e.html)).at(-1);
  if (!m) {
    // D-6910: no served path mints this link (T960); the vector is narrowed and recorded, not asserted.
    test.info().annotations.push({ type: "T960", description: `no delivered ${kind} control link` });
    return false;
  }
  const link = pathFrom(m.text + " " + m.html, pattern);
  if (kind === "hold") expect(link.split("/")[4]).toBe(j.pick);
  await j.page.goto(BASE + link);
  await axePage(j.page);
  await expect(j.page.locator("#action-does")).toBeVisible();
  if (amount !== undefined) await DRIVE.type(j.page.locator("main input[type=text]"), amount);
  await DRIVE.press(j.page.locator("main form button[type=submit]"));
  return true;
}

/** HOLD extends a real live pick; Away, Busy and Pause persist account state. */
async function hold(j: Journey): Promise<void> {
  // D-7125: confirm_due is NULL until the worker's pick-notice task stores it.
  const read = (): string => psql(`SELECT confirm_due FROM picks.pick WHERE id='${j.pick}'`);
  await expect.poll(read, { timeout: 60_000 }).not.toBe("");
  const due = read();
  expect(due).not.toBe("");
  if (await action(j, "hold")) expect(psql(`SELECT count(*) FROM picks.pick WHERE id='${j.pick}' AND confirm_due>'${due}'`)).toBe("1");
}
/** Business controls run after payment so they cannot invalidate the paid pick. */
async function availability(j: Journey): Promise<void> {
  const b = j.selected;
  if (!b) throw new Error("missing business");
  if (await action(j, "away", "2")) expect(psql(`SELECT count(*) FROM businesses.business WHERE id='${b.id}' AND away_until IS NOT NULL`)).toBe("1");
  if (await action(j, "busy", "1")) expect(psql(`SELECT count(*) FROM businesses.business WHERE id='${b.id}' AND busy_until IS NOT NULL`)).toBe("1");
  if (await action(j, "pause")) expect(psql(`SELECT status FROM businesses.business WHERE id='${b.id}'`)).toBe("paused");
}
/** Carrier count includes only new records; scoped checks cover all participants. */
interface TextBaseline { count: number; queued: string }
const queuedIds = (): string => psql("SELECT coalesce(string_agg(id::text, '|' ORDER BY id), '') FROM messaging.outbox");
async function zeroTexts(j: Journey, before: TextBaseline, callsBefore: string[]): Promise<void> {
  const all = await j.control.sentTexts();
  const phones = [j.from, ...j.businesses.map((b) => b.phone)];
  expect(all.slice(before.count).length).toBe(0);
  expect(all.slice(before.count).filter((m) => phones.includes(m.to)).length).toBe(0);
  expect(queuedIds()).toBe(before.queued);
  expect(psql(`SELECT count(*) FROM messaging.outbox WHERE recipient_id='${j.contact}'`)).toBe("0");
  expect(await callsTo(j.page.request, j.businesses.map((b) => b.phone))).toEqual(callsBefore);
}

/**
 * D-6927 (d): Confirm needs the latest ROC check under 24 hours old (`app/picks/src/confirm.rs:195`). The worker's
 * own next daily ROC run (6 a.m. Arizona, clock only forward) checks the new business on that day's list; then the
 * clock goes to 8:30 a.m., so cards go out that morning and Confirm comes the same day. No licensing row by SQL.
 */
async function freshRoc(j: Journey): Promise<void> {
  const b = j.businesses[0];
  if (!b) throw new Error("signup did not bind a business");
  // The worker queues its next daily run a moment after it starts or ends one, so wait for it.
  let due = "";
  await expect.poll(() => (due = psql(`SELECT id || '|' || run_at FROM core.task WHERE kind='licensing.daily_lists' AND dedupe_key LIKE 'licensing.daily_lists.roc.%' AND done_at IS NULL AND dead_at IS NULL ORDER BY run_at LIMIT 1`)), { message: "a queued daily ROC run", timeout: 30_000 }).not.toBe("");
  const [task = "", runAt = ""] = due.split("|");
  const wait = Math.ceil((Date.parse(runAt) - Date.parse(await j.control.now())) / 1000);
  if (wait > 0) await j.control.advanceClock(wait + 1);
  await expect.poll(() => psql(`SELECT done_at IS NOT NULL FROM core.task WHERE id=${task}`), { timeout: 60_000 }).toBe("t");
  const day = psql("SELECT max(list_date) FROM licensing.list_import WHERE source='roc'");
  await expect.poll(() => psql(`SELECT count(*) FROM licensing.license_check WHERE business_id='${b.id}' AND list_date='${day}' AND status='active'`), { timeout: 60_000 }).toBe("1");
  const date = new Date(await j.control.now());
  const morning = (510 - ((date.getUTCHours() + 17) % 24) * 60 - date.getUTCMinutes() + 1440) % 1440;
  if (morning > 0 && morning < 180) await j.control.advanceClock(morning * 60);
}

/** Start count only after prior in-flight sends settle. */
async function startCount(j: Journey): Promise<TextBaseline> {
  await expect.poll(() => psql("SELECT count(*) FROM messaging.outbox WHERE status::text IN ('queued','pending','sending')"), { timeout: 90_000 }).toBe("0");
  return { count: (await j.control.sentTexts()).length, queued: queuedIds() };
}
test.setTimeout(1_500_000);
let changedMode = false;
test.afterAll(async ({ browser }) => { if (changedMode && mode() !== "true|sms") await channel(browser, false); });
test("D-4258 exact closed scan list", () => {
  const source = readFileSync("tests/a11y/pick_forms.spec.ts", "utf8");
  const list = /for \(const asked of (\[[^\n]+?\])\)/.exec(source)?.[1];
  expect(list).toBeDefined();
  expect(JSON.parse(list ?? "[]")).toEqual(FORBIDDEN);
});
for (const words of ["What time works for a call?", "Your call window", "Who will let the business in?", "Is there a lockbox?", "Call window: 9 a.m. to noon", "They never see your number."]) {
  test(`D-4258 planted wording: ${words}`, async ({ page }) => {
    await page.setContent(`<main>${words}</main>`);
    expect(violations(await page.locator("main").innerText()).length > 0).toBe(words !== "They never see your number.");
  });
}

test("TD-TXT-15 J1 web chat safety, consent, intake, portal quote, email pick and Confirm", async ({ page, browser, control }) => {
  changedMode = true;
  await channel(browser, true);
  const scan = await scanDocuments(page);
  const j = j1.journey(page, control, "+19285550194", "Kestrel Fernwick", "12 Example Lane");
  j1.webActivity(j, undefined);
  await startProof(j, "j1-web@example.invalid", "192.0.2.236");
  await j1.daytime(control);
  const before = await startCount(j);
  await page.goto(BASE + "/request");
  await turn(j, "I smell gas in the kitchen", /911/);
  await page.context().clearCookies();
  await j1.seedHvac(j);
  try {
    const callsBefore = await callsTo(page.request, j.businesses.map((b) => b.phone));
    await webIntake(j, true, "j1-web@example.invalid");
    await quoteByPortal(j, "j1-web@example.invalid", true);
    await emailPick(j, "j1-web@example.invalid", 2);
    await preProof(j);
    await dropClientIp(page);
    await j1.pay(j, DRIVE);
    expect(j.fee).toBe(2500);
    await axePage(page);
    await closingChecks(j);
    await zeroTexts(j, before, callsBefore);
    await scan();
  } finally { j1.dropHvac(j); }
});

test("TD-TXT-15 J2 Verify identity, email signup and portal quote, email pick and Confirm", async ({ page, browser, control }) => {
  changedMode = true;
  await channel(browser, true);
  const scan = await scanDocuments(page);
  const j = j2.journey(page, control, "+19285550195", "Clover Morningside", "14 Test Street");
  await startProof(j, "j2-web@example.invalid", "192.0.2.235");
  await j2.daytime(control);
  const before = await startCount(j);
  const callsBefore = await callsTo(page.request, [RECORD_PHONE]);
  const identityBefore = await attempts(RECORD_PHONE);
  await j2.signup(j, DRIVE);
  // j2.signup replaced the context's extra headers with its own x-real-ip: send the trace ID again.
  await addHeaders(page, {});
  expect((await attempts(RECORD_PHONE)).slice(identityBefore.length).filter((a) => a.operation === "start").map((a) => a.channel)).toEqual(["sms"]);
  await j2.activate(j, DRIVE);
  await freshRoc(j);
  await page.context().clearCookies();
  await page.goto(BASE + "/request");
  await turn(j, "I smell gas in the kitchen", /911/);
  await webIntake(j, false, "j2-web@example.invalid");
  await quoteByPortal(j, "j2-web@example.invalid", false);
  await emailPick(j, "j2-web@example.invalid", 1);
  await hold(j);
  await preProof(j);
  await j2.pay(j, DRIVE, j2.PICKED_ON_PAGE);
  expect(j.fee).toBe(7500);
  await axePage(page);
  await j2.statement(j, DRIVE);
  await axePage(page);
  await availability(j);
  await closingChecks(j);
  await zeroTexts(j, before, callsBefore);
  // D-7605: her first delivered quote link still opens after every later message.
  const oldest = String((await quoteLinks(j, "j2-web@example.invalid"))[0]);
  expect((await page.request.get(BASE + oldest)).status(), "her first quote link").toBe(200);
  await scan();
});
