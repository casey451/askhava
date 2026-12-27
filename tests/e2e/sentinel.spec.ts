// T120, TD-PRIV-02 (TD-PRIV-13's panic, log-shape and schema cases are T966's Rust tests); PRIV-005/006/016/017/019/028;
// D-3891, D-6334, D-6792, D-6982, D-6987, D-7006, D-7121, D-7122, D-7123, D-7124. Fake data only.
// The J1 sentinel: `j1_full.ts`'s `runSentinelJourney` runs J1's own steps, unchanged, on the J1 canary
// (`canaries("J1")`, +19285550148): intake, photo, name and address, card, both quotes, the page pick,
// the settled Confirm and charge, the released pick, the masked call, day three and the closing checks.
// T967's `runSentinel` scans every non-vault table, the server logs, cards, pages and pre-release
// business texts and emails at the pre-release (business Confirm page, before the press) and closing
// checkpoints against `verifyCheckpoint`'s exact recipient, release and disclosure inventory, so only
// the released business sees the spec-authorized fields and never her phone (PRIV-005, PRIV-006). This spec
// also scans the full body of every text-like business reply (`/b/…` HTML with its attributes, hidden inputs
// and scripts, and JSON such as Confirm's state) for the J1 canary phone, as the J2 sentinel does (D-6987, D-7121),
// and the full URL (query included) and every raw header line, `Set-Cookie` included, of every `/b/…` reply,
// redirects included (D-7123, D-7124).
// Residuals for T958: the journey Sentry envelope and AI-stand-in input clauses (D-6792,
// `journey_proof.ts:5`) and the per-checkpoint keyed-web log proof (D-6982); AI transport proof is T966's.
import { expect } from "@playwright/test";
import type { BrowserContext, Response } from "@playwright/test";
import { test } from "./fixtures";
import { keyedUrl } from "./keyed";
import { runSentinelJourney } from "./j1_full";
import { canaries, captureControls, detectorControls, runSentinel } from "./sentinel_helpers";
import { verifyCheckpoint } from "./sentinel_inventory";

/** One served business reply's body and media type, or the reason it could not be read; `nav` marks a top-frame document. */
interface Served { path: string; type: string; body?: string; error?: string; nav?: boolean }
/** The reply's media type, lower-cased, without parameters. */
function mediaType(headers: Record<string, string>): string {
  return (headers["content-type"] ?? "").split(";")[0]?.trim().toLowerCase() ?? "";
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
/** A top-frame business document's DOM, read inside that document at its own `DOMContentLoaded`. */
interface Loaded { path: string; href: string; html: string }
/** The page-side reporter's binding name; the reporter runs in every new document of the journey's context. */
const DOM_BINDING = "__t120LoadedDom";
/**
 * Runs at each document's start: at its `DOMContentLoaded` a top-frame document sends its own URL and
 * serialized DOM in one synchronous step, so the DOM always belongs to the URL sent with it (D-7122).
 */
const DOM_REPORTER = `(() => {
  if (window !== window.top) return;
  document.addEventListener("DOMContentLoaded", () => {
    window.${DOM_BINDING}(location.href, document.documentElement.outerHTML);
  }, { once: true });
})();`;
/** Whether this reply loads a page's top-frame document (a navigation, not a fetch, sub-resource or frame). */
function topDocument(response: Response): boolean {
  const request = response.request();
  if (!request.isNavigationRequest() || request.serviceWorker() !== null) return false;
  return request.frame().parentFrame() === null;
}
/** One raw header line, as `Response.headersArray()` gives it: cookie headers included, repeats kept apart. */
interface HeaderLine { name: string; value: string }
/** A reply's head as one scannable text: its full URL with the query, its status and every header line (D-7123, D-7124). */
function replyHead(href: string, status: number, headers: readonly HeaderLine[]): string {
  return [`${String(status)} ${href}`, ...headers.map(({ name, value }) => `${name.toLowerCase()}: ${value}`)].join("\n");
}
/**
 * The reply's head with every raw header line: `headers()` omits security-related ones such as
 * `Set-Cookie` (Playwright's `Response.headers` doc), so `headersArray()` is awaited; an unread head fails (D-7124).
 */
function servedHead(response: Response, url: URL): Promise<Served> {
  const head = (lines: readonly HeaderLine[]): Served => ({ path: url.pathname, type: "reply head", body: replyHead(url.href, response.status(), lines) });
  return response.headersArray().then(head, (error: unknown) => ({ path: url.pathname, type: "reply head", error: String(error) }));
}
/** One served `/b/…` reply: a text-like body is read; a top-frame document of another type is counted, with nothing to scan. */
function servedReply(response: Response, path: string): Promise<Served> | undefined {
  const type = mediaType(response.headers());
  const nav = topDocument(response);
  if (!textLike(type)) return nav ? Promise.resolve({ path, type, nav, body: "" }) : undefined;
  return response.text().then((body) => ({ path, type, nav, body }), (error: unknown) => ({ path, type, nav, error: String(error) }));
}
/**
 * Record the head (full URL, status, headers; redirects included) of every `/b/…` reply in this context,
 * the body of every text-like non-redirect one, and the DOM of every
 * top-frame `/b/…` document as it loads: a page the journey leaves at once (the emailed sign-in link's
 * "You're signed in" page) no longer has a readable body, so its DOM, with every attribute, hidden input,
 * meta tag and script, stands in (D-7121, D-7122). Returns the function that stops recording.
 */
async function recordBusinessPages(context: BrowserContext, served: Promise<Served>[], loaded: Loaded[]): Promise<() => void> {
  const origin = new URL(keyedUrl()).origin;
  const business = (url: URL): boolean => url.origin === origin && url.pathname.startsWith("/b/");
  let active = true;
  await context.exposeBinding(DOM_BINDING, (_source, href: string, html: string) => {
    const url = new URL(href);
    if (active && business(url)) loaded.push({ path: url.pathname, href, html });
  });
  await context.addInitScript(DOM_REPORTER);
  const listener = (response: Response): void => {
    const url = new URL(response.url());
    const status = response.status();
    if (!business(url)) return;
    served.push(servedHead(response, url));
    if (status >= 300 && status < 400) return;
    const reply = servedReply(response, url.pathname);
    if (reply !== undefined) served.push(reply);
  };
  context.on("response", listener);
  return () => {
    active = false;
    context.off("response", listener);
  };
}
/**
 * Every loaded DOM joins the scan. Each top-frame document reports its DOM once, so per path the DOMs
 * beyond that path's readable (or non-HTML) document replies are the unreadable HTML documents' own; only
 * that many unreadable `text/html` document replies are excused, so a GET's DOM never covers the POST
 * reply on its path; a JSON or non-document reply is never excused (D-7122).
 */
function withLoaded(served: readonly Served[], loaded: readonly Loaded[]): Served[] {
  const spare = new Map<string, number>();
  const add = (path: string, n: number): void => {
    spare.set(path, (spare.get(path) ?? 0) + n);
  };
  for (const l of loaded) add(l.path, 1);
  for (const p of served) if (p.nav === true && (p.error === undefined || p.type !== "text/html")) add(p.path, -1);
  const excused = (p: Served): boolean => {
    if (p.error === undefined || p.type !== "text/html" || p.nav !== true || (spare.get(p.path) ?? 0) <= 0) return false;
    add(p.path, -1);
    return true;
  };
  return [...served.filter((p) => !excused(p)), ...loaded.map((l) => ({ path: l.path, type: "loaded DOM", body: `${l.href}\n${l.html}` }))];
}
/** Synthetic controls: an unreadable reply stays a failure unless its own document's DOM is among those read (D-7122). */
function withLoadedControls(): void {
  const failed = (pages: Served[]): string[] => pages.filter((p) => p.error !== undefined).map((p) => `${p.type} ${p.path}`);
  const path = "/b/sign-in/t0";
  const lost: Served = { path, type: "text/html", nav: true, error: "navigated away" };
  const read: Served = { path, type: "text/html", nav: true, body: "<p></p>" };
  const dom = (at = path): Loaded => ({ path: at, href: `http://127.0.0.1${at}`, html: "<p></p>" });
  const one = ["text/html /b/sign-in/t0"];
  expect(failed(withLoaded([lost], [])), "no DOM keeps the failure").toEqual(one);
  expect(failed(withLoaded([lost], [dom()])), "its own DOM excuses it").toEqual([]);
  expect(failed(withLoaded([lost], [dom("/b/jobs/1")])), "another path's DOM never excuses it").toEqual(one);
  expect(failed(withLoaded([lost, lost], [dom()])), "two unreadable replies with one DOM keep one failure").toEqual(one);
  expect(failed(withLoaded([read, lost], [dom()])), "a GET's DOM never covers the POST reply").toEqual(one);
  expect(failed(withLoaded([read, read, lost], [dom(), dom()])), "the signed-in page without its DOM fails").toEqual(one);
  expect(failed(withLoaded([read, read, lost], [dom(), dom(), dom()])), "every document's DOM read passes").toEqual([]);
  expect(failed(withLoaded([{ ...lost, nav: false }], [dom()])), "a non-document reply is never excused").toEqual(one);
  const json: Served = { ...lost, type: "application/json" };
  expect(failed(withLoaded([json], [dom()])), "JSON is never excused").toEqual(["application/json /b/sign-in/t0"]);
  expect(failed(withLoaded([{ ...read, type: "image/png", body: "" }, lost], [dom()])), "a non-HTML document's DOM never excuses").toEqual(one);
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
/** A phone in a redirect `Location`, any header or a reply URL's query is caught; a session cookie and another fake phone are not (D-7123). */
function headControls(phone: string, other: string): void {
  const d = phone.slice(-10);
  const job = "http://127.0.0.1/b/jobs/j0";
  const base = [{ name: "Set-Cookie", value: "laftly_session=Zk3qP9x0Rr2LmT8wYc5Nb1Hd; Path=/; HttpOnly; SameSite=Lax" }, { name: "Date", value: "Fri, 11 Dec 2026 06:42:28 GMT" }];
  const head = (status: number, extra: HeaderLine[], href = job): string => replyHead(href, status, [...base, ...extra]);
  for (const location of [`/b/jobs/j0?call=${encodeURIComponent(phone)}`, `tel:${phone}`, `/b/jobs/j0#${d.slice(3, 6)}-${d.slice(6)}`]) {
    expect(showsPhone(head(303, [{ name: "Location", value: location }]), phone), `planted Location ${location} missed`).toBe(true);
  }
  expect(showsPhone(head(200, [{ name: "X-Call", value: `(${d.slice(0, 3)}) ${d.slice(3, 6)}-${d.slice(6)}` }]), phone), "planted header phone missed").toBe(true);
  expect(showsPhone(head(200, [], `${job}?call=%2B1${d}`), phone), "planted URL query phone missed").toBe(true);
  expect(showsPhone(head(303, [{ name: "Location", value: `/b/jobs/j0?call=%2B1${other}` }]), phone), "harmless other phone in Location flagged").toBe(false);
  expect(showsPhone(head(303, [{ name: "Location", value: "/b/jobs/j0" }]), phone), "harmless session cookie and date flagged").toBe(false);
}
/**
 * On a real captured head carrying `Set-Cookie` (the business sign-in's session cookie), a flash cookie
 * holding the phone is caught, in a second `Set-Cookie` line or inside the real cookie's own value, while
 * the real head itself stays clean; this proves cookie headers reach the scan (D-7124).
 */
function cookieControls(pages: readonly Served[], phone: string, other: string): void {
  const real = pages.find((p) => p.type === "reply head" && /^set-cookie: [^=\n]+=/m.test(p.body ?? ""))?.body ?? "";
  expect(real, "a business reply's real Set-Cookie line was captured").not.toBe("");
  const d = phone.slice(-10);
  const flash = (shown: string): string => `${real}\nset-cookie: laftly_flash=${encodeURIComponent(`Call ${shown}`)}; Path=/; HttpOnly`;
  for (const shown of [phone, `(${d.slice(0, 3)}) ${d.slice(3, 6)}-${d.slice(6)}`, `${d.slice(3, 6)}-${d.slice(6)}`]) {
    expect(showsPhone(flash(shown), phone), `planted Set-Cookie phone ${shown} missed`).toBe(true);
  }
  expect(showsPhone(real.replace(/^(set-cookie: [^=\n]+=)/m, `$1${encodeURIComponent(phone)}.`), phone), "phone inside the real cookie value missed").toBe(true);
  expect(showsPhone(flash(`+1${other}`), phone), "harmless other phone in Set-Cookie flagged").toBe(false);
  expect(showsPhone(real, phone), "harmless real session cookie flagged").toBe(false);
}
/** Every business reply is readable and phone-free; planted markup and JSON leaks are caught and another fake phone is not (D-6987). */
function scanBusinessPages(pages: readonly Served[]): void {
  const phones = canaries("J1").map((c) => c.phone);
  expect(pages.filter((p) => p.error !== undefined).map((p) => `${p.path}: ${p.error ?? ""}`)).toEqual([]);
  const released = pages.find((p) => /^\/b\/picks\/[^/]+$/.test(p.path) && p.type === "text/html");
  expect(released, "the released-pick page was served").toBeDefined();
  const confirm = pages.find((p) => /^\/b\/picks\/[^/]+\/confirm$/.test(p.path) && p.type === "application/json");
  expect(confirm, "a JSON Confirm reply was captured").toBeDefined();
  expect(pages.some((p) => p.type === "reply head" && /^3\d\d /.test(p.body ?? "")), "a business redirect's head was captured").toBe(true);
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
    headControls(phone, other);
    cookieControls(pages, phone, other);
  }
}

test("TD-PRIV-02 J1 detector positive and harmless controls", () => {
  detectorControls();
});

test("TD-PRIV-02 J1 bounded process capture controls", () => {
  captureControls();
});

test("TD-PRIV-02 J1 loaded-DOM stand-in controls", () => {
  withLoadedControls();
});

test("TD-PRIV-02 J1 full served journey, pre-release and closing privacy scans", async ({ page, browser, control }) => {
  test.setTimeout(1_800_000);
  // J1 signs the business in on the journey's own context, so every business reply passes through it.
  const pages: Promise<Served>[] = [];
  const loaded: Loaded[] = [];
  const stop = await recordBusinessPages(page.context(), pages, loaded);
  try {
    await runSentinel("J1", page, browser, control, runSentinelJourney, verifyCheckpoint);
  } finally {
    stop();
  }
  // A navigation can leave a body read pending until its page closes. End the capture
  // before awaiting those reads. Unread headers and bodies still go through the checks below.
  await page.context().close();
  scanBusinessPages(withLoaded(await Promise.all(pages), loaded));
});
