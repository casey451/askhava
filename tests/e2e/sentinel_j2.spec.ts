// T968, TD-PRIV-02; PRIV-005/006/016/017/019/020/028, PICK-024; D-3891, D-3892, D-6334, D-6794, D-6933, D-6987. Fake data only.
// The J2 sentinel: T970's `runSentinelJourney` runs J2's own steps, unchanged, on the J2 canaries, and
// T967's `runSentinel` scans every non-vault table, the server logs, cards, pages and pre-release
// business texts and emails at the pre-release and closing checkpoints against `verifyCheckpoint`'s
// exact recipient, release and disclosure inventory. This spec also scans the full body of every
// text-like business reply (`/b/…` HTML with its attributes, hidden inputs and scripts, and JSON such as
// Confirm's state) for the J2 canary phones, which no business reply may ever carry (D-6987). Sentry envelopes and AI-stand-in input are T958's residual (D-6693,
// `journey_proof.ts:5`); AI transport proof is T966's.
import { expect } from "@playwright/test";
import type { BrowserContext, Response } from "@playwright/test";
import { test } from "./fixtures";
import { keyedUrl, psql } from "./keyed";
import { runSentinelJourney } from "./j2_full";
import { canaries, captureControls, detectorControls, runSentinel } from "./sentinel_helpers";
import { verifyCheckpoint } from "./sentinel_inventory";

/** D-6794: this spec's own sign-up address; `j2_full.ts` signs up from `JOURNEY_IP`, which j2_full.spec.ts spends. */
const SENTINEL_IP = "192.0.2.68";
const JOURNEY_IP = "192.0.2.181";
/** Today's sign-ups counted for one client IP (`portals.signups_per_ip`, `rate_limit::ip_bucket`). */
function signups(ip: string): number {
  return Number(psql(`SELECT coalesce(sum(hits),0) FROM core.rate_limit WHERE bucket='portals.signups_per_ip:ip:${ip}'`));
}

/** One served business reply's body and media type, or the reason it could not be read. */
interface Served { path: string; type: string; body?: string; error?: string }
/** The response's media type, lower-cased, without parameters. */
function mediaType(response: Response): string {
  return (response.headers()["content-type"] ?? "").split(";")[0]?.trim().toLowerCase() ?? "";
}
/** Whether a media type carries text a phone could be written in: `text/*`, `application/json` or any `+json` (D-6987). */
function textLike(type: string): boolean {
  return type.startsWith("text/") || type === "application/json" || type.endsWith("+json");
}
/** Separators a phone may be written with between digit groups (same class as `sentinel_helpers.ts` `localPhone`). */
const SEP = "[ \\u00a0.()\\-\\u2010-\\u2015/]{0,3}";
/** Undo percent, `\uXXXX` and HTML numeric-entity escapes, as `tel:%2B1…`, script JSON or entity-encoded attributes carry them. */
function unescaped(html: string): string {
  return html.replace(/%([0-9a-f]{2})/gi, (_, hex: string) => String.fromCharCode(Number.parseInt(hex, 16)))
    .replace(/\\u([0-9a-f]{4})/gi, (_, hex: string) => String.fromCharCode(Number.parseInt(hex, 16)))
    .replace(/&#(?:x([0-9a-f]{1,6})|([0-9]{1,7}));/gi, (whole: string, hex: string | undefined, dec: string | undefined) => {
      const code = hex === undefined ? Number(dec) : Number.parseInt(hex, 16);
      return code <= 0x10ffff ? String.fromCodePoint(code) : whole;
    });
}
/** PRIV-016, PICK-024: the canary phone in its 10-digit (optionally +1) or bare 7-digit local form, on digit boundaries. */
function showsPhone(html: string, phone: string): boolean {
  const d = phone.slice(-10);
  const full = new RegExp(`(?<!\\d)(?:\\+?1${SEP})?${d.slice(0, 3)}${SEP}${d.slice(3, 6)}${SEP}${d.slice(6)}(?!\\d)`);
  const local = new RegExp(`(?<!\\d)${d.slice(3, 6)}${SEP}${d.slice(6)}(?!\\d)`);
  const text = unescaped(html);
  return full.test(text) || local.test(text);
}
/** Record the body of every text-like `/b/…` reply in this context, redirects aside. */
function recordBusinessPages(context: BrowserContext, served: Promise<Served>[]): (response: Response) => void {
  const origin = new URL(keyedUrl()).origin;
  const listener = (response: Response): void => {
    const url = new URL(response.url());
    const status = response.status();
    if (url.origin !== origin || !url.pathname.startsWith("/b/") || (status >= 300 && status < 400)) return;
    const type = mediaType(response);
    if (!textLike(type)) return;
    const path = url.pathname;
    served.push(response.text().then((body) => ({ path, type, body }), (error: unknown) => ({ path, type, error: String(error) })));
  };
  context.on("response", listener);
  return listener;
}
/** A JSON Confirm reply carrying the phone is caught and one carrying another fake phone is not (D-6987, D-7118). */
function jsonControls(reply: string, phone: string, other: string): void {
  const d = phone.slice(-10);
  const state = JSON.parse(reply) as Record<string, unknown>;
  for (const shown of [phone, `(${d.slice(0, 3)}) ${d.slice(3, 6)}-${d.slice(6)}`, `${d.slice(3, 6)}-${d.slice(6)}`]) {
    const planted = JSON.stringify({ ...state, state: "paid", message: `Call the homeowner at ${shown}` });
    expect(showsPhone(planted, phone), "planted JSON confirm phone missed").toBe(true);
  }
  expect(showsPhone(reply.replace(/\}\s*$/, `,"phone":"\\u002b1${d}"}`), phone), "escaped JSON confirm phone missed").toBe(true);
  expect(showsPhone(JSON.stringify({ ...state, message: `Call +1${other}` }), phone), "harmless other phone flagged in JSON").toBe(false);
}
/** Every business reply is readable and phone-free; planted markup and JSON leaks are caught and another fake phone is not (D-6987). */
function scanBusinessPages(pages: readonly Served[]): void {
  const phones = canaries("J2").map((c) => c.phone);
  expect(pages.filter((p) => p.error !== undefined).map((p) => p.path)).toEqual([]);
  const released = pages.find((p) => /^\/b\/picks\/[^/]+$/.test(p.path) && p.type === "text/html");
  expect(released, "the released-pick page was served").toBeDefined();
  const confirm = pages.find((p) => /^\/b\/picks\/[^/]+\/confirm$/.test(p.path) && p.type === "application/json");
  expect(confirm, "a JSON Confirm reply was captured").toBeDefined();
  for (const p of pages) for (const phone of phones) expect(showsPhone(p.body ?? "", phone), `business reply ${p.path} (${p.type}): forbidden phone`).toBe(false);
  const base = released?.body ?? "";
  for (const phone of phones) {
    const d = phone.slice(-10);
    const planted = [`<a href="tel:${phone}">Call</a>`, `<div data-phone="${d.slice(0, 3)}-${d.slice(3, 6)}-${d.slice(6)}"></div>`,
      `<input type="hidden" name="p" value="(${d.slice(0, 3)}) ${d.slice(3, 6)}-${d.slice(6)}">`, `<script>{"phone":"\\u002b1${d}"}</script>`,
      `<a href="tel:${encodeURIComponent(phone)}">`, `<span title="${Array.from(d, (c) => `&#${String(c.charCodeAt(0))};`).join("")}"></span>`,
      `<meta content="${d.slice(3, 6)}.${d.slice(6)}">`];
    for (const leak of planted) expect(showsPhone(base.replace("</main>", `${leak}</main>`), phone), "planted business page phone missed").toBe(true);
    const other = `${d.slice(0, 6)}${String((Number(d.slice(6)) + 7) % 10_000).padStart(4, "0")}`;
    expect(showsPhone(`${base}<a href="tel:+1${other}">`, phone), "harmless other phone flagged").toBe(false);
    jsonControls(confirm?.body ?? "{}", phone, other);
  }
}

test("TD-PRIV-02 J2 detector positive and harmless controls", () => {
  detectorControls();
});

test("TD-PRIV-02 J2 bounded process capture controls", () => {
  captureControls();
});

test("TD-PRIV-02 J2 full served journey, pre-release and closing privacy scans", async ({ page, browser, control }) => {
  test.setTimeout(1_800_000);
  // The journey's `signup` sets its own context header, so this spec's address goes on each request it routes.
  const served = `${keyedUrl()}/**`;
  await page.context().route(served, (route) => route.continue({ headers: { ...route.request().headers(), "x-real-ip": SENTINEL_IP } }));
  const pages: Promise<Served>[] = [];
  const listener = recordBusinessPages(page.context(), pages);
  const before = { own: signups(SENTINEL_IP), journey: signups(JOURNEY_IP) };
  try {
    await runSentinel("J2", page, browser, control, runSentinelJourney, verifyCheckpoint);
  } finally {
    page.context().off("response", listener);
    await page.context().unroute(served);
  }
  scanBusinessPages(await Promise.all(pages));
  expect(signups(SENTINEL_IP) - before.own).toBe(1);
  expect(signups(JOURNEY_IP)).toBe(before.journey);
});
