// T120, TD-PRIV-02 (TD-PRIV-13's panic, log-shape and schema cases are T966's Rust tests); PRIV-005/006/016/017/019/028;
// D-3891, D-6334, D-6792, D-6982, D-6987, D-7006, D-7121, D-7122. Fake data only.
// The J1 sentinel: `j1_full.ts`'s `runSentinelJourney` runs J1's own steps, unchanged, on the J1 canary
// (`canaries("J1")`, +19285550148): intake, photo, name and address, card, both quotes, the page pick,
// the settled Confirm and charge, the released pick, the masked call, day three and the closing checks.
// T967's `runSentinel` scans every non-vault table, the server logs, cards, pages and pre-release
// business texts and emails at the pre-release (business Confirm page, before the press) and closing
// checkpoints against `verifyCheckpoint`'s exact recipient, release and disclosure inventory, so only
// the released business sees the spec-authorized fields and never her phone (PRIV-005, PRIV-006). This spec
// also scans the full body of every text-like business reply (`/b/…` HTML with its attributes, hidden inputs
// and scripts, and JSON such as Confirm's state) for the J1 canary phone, as the J2 sentinel does (D-6987, D-7121).
// Residuals for T958: the journey Sentry envelope and AI-stand-in input clauses (D-6792,
// `journey_proof.ts:5`) and the per-checkpoint keyed-web log proof (D-6982); AI transport proof is T966's.
import { expect } from "@playwright/test";
import type { BrowserContext, Page, Response } from "@playwright/test";
import { test } from "./fixtures";
import { keyedUrl } from "./keyed";
import { runSentinelJourney } from "./j1_full";
import { canaries, captureControls, detectorControls, runSentinel } from "./sentinel_helpers";
import { verifyCheckpoint } from "./sentinel_inventory";

/** One served business reply's body and media type, or the reason it could not be read; `nav` names a page navigation's document. */
interface Served { path: string; type: string; body?: string; error?: string; nav?: string | undefined }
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
/** A business document's DOM as the browser loaded it, keyed by its own navigation; no `html` when it moved on before the read. */
interface Loaded { path: string; nav: string; html?: string }
/** Per page, the key of its latest main-frame navigation reply: `<page>:<n>`, the n-th document that page loaded. */
class Navigations {
  private readonly ids = new WeakMap<Page, number>();
  private readonly counts = new WeakMap<Page, number>();
  private next = 0;
  /** The key of the page's current document, or undefined before its first recorded navigation. */
  current(page: Page): string | undefined {
    const n = this.counts.get(page);
    return n === undefined ? undefined : `${String(this.id(page))}:${String(n)}`;
  }
  /** Count a new main-frame navigation reply on the page and return its document's key. */
  advance(page: Page): string {
    this.counts.set(page, (this.counts.get(page) ?? 0) + 1);
    return this.current(page) ?? "";
  }
  private id(page: Page): number {
    const known = this.ids.get(page);
    if (known !== undefined) return known;
    this.ids.set(page, ++this.next);
    return this.next;
  }
}
/** The page whose main frame this reply navigates, or undefined for a sub-resource, fetch or frame reply. */
function navigatedPage(response: Response): Page | undefined {
  const request = response.request();
  if (!request.isNavigationRequest() || request.serviceWorker() !== null) return undefined;
  const frame = request.frame();
  return frame.parentFrame() === null ? frame.page() : undefined;
}
/**
 * Record the body of every text-like `/b/…` reply in this context, redirects aside, and the DOM of every
 * `/b/…` document as it loads, keyed to its own navigation reply: a page the journey leaves at once (the
 * emailed sign-in page) no longer has a readable body, so that document's DOM, with every attribute,
 * hidden input, meta tag and script, stands in, read only if no later navigation or URL change came
 * between its `domcontentloaded` and the end of the read (D-7121, D-7122).
 */
function recordBusinessPages(context: BrowserContext, served: Promise<Served>[], loaded: Promise<Loaded>[]): () => void {
  const origin = new URL(keyedUrl()).origin;
  const business = (url: URL): boolean => url.origin === origin && url.pathname.startsWith("/b/");
  const navs = new Navigations();
  const listener = (response: Response): void => {
    const url = new URL(response.url());
    const status = response.status();
    if (status >= 300 && status < 400) return;
    const navigated = navigatedPage(response);
    const nav = navigated === undefined ? undefined : navs.advance(navigated);
    const type = mediaType(response.headers());
    if (!business(url) || !textLike(type)) return;
    const path = url.pathname;
    served.push(response.text().then((body) => ({ path, type, body, nav }), (error: unknown) => ({ path, type, error: String(error), nav })));
  };
  const handlers = new Map<Page, () => void>();
  const watch = (page: Page): void => {
    const onLoad = (): void => {
      const nav = navs.current(page);
      const before = page.url();
      if (nav === undefined || !business(new URL(before))) return;
      const path = new URL(before).pathname;
      const same = (): boolean => page.url() === before && navs.current(page) === nav;
      loaded.push(page.content().then((html) => (same() ? { path, nav, html } : { path, nav }), () => ({ path, nav })));
    };
    handlers.set(page, onLoad);
    page.on("domcontentloaded", onLoad);
  };
  context.pages().forEach(watch);
  context.on("page", watch);
  context.on("response", listener);
  return () => {
    context.off("response", listener);
    context.off("page", watch);
    for (const [page, onLoad] of handlers) page.off("domcontentloaded", onLoad);
  };
}
/**
 * Every readable loaded DOM joins the scan; an unreadable HTML navigation reply is dropped only when the
 * DOM of that same document (same navigation key, same path) was read, never on another reply's DOM (D-7122).
 */
function withLoaded(served: readonly Served[], loaded: readonly Loaded[]): Served[] {
  const doms = loaded.flatMap((l) => (l.html === undefined ? [] : [{ path: l.path, type: "loaded DOM", body: l.html, nav: l.nav }]));
  const covered = new Set(doms.map((d) => `${d.nav} ${d.path}`));
  const excused = (p: Served): boolean => p.error !== undefined && p.type === "text/html" && p.nav !== undefined && covered.has(`${p.nav} ${p.path}`);
  return [...served.filter((p) => !excused(p)), ...doms];
}
/** Synthetic controls: an unreadable reply stays a failure without its own document's DOM, even beside a DOM of its path (D-7122). */
function withLoadedControls(): void {
  const failed = (pages: Served[]): string[] => pages.filter((p) => p.error !== undefined).map((p) => `${p.nav ?? "-"} ${p.path}`);
  const lost = (path: string, nav?: string): Served => ({ path, type: "text/html", error: "navigated away", nav });
  const path = "/b/sign-in/t0";
  expect(failed(withLoaded([lost(path, "1:1")], [])), "no DOM keeps the failure").toEqual(["1:1 /b/sign-in/t0"]);
  expect(failed(withLoaded([lost(path, "1:1")], [{ path, nav: "1:1" }])), "an unread DOM keeps the failure").toEqual(["1:1 /b/sign-in/t0"]);
  expect(failed(withLoaded([lost(path, "1:1")], [{ path, nav: "1:1", html: "<p></p>" }])), "its own DOM excuses it").toEqual([]);
  const two = withLoaded([lost(path, "1:1"), lost(path, "1:2")], [{ path, nav: "1:1", html: "<p></p>" }]);
  expect(failed(two), "two unreadable replies with one DOM keep one failure").toEqual(["1:2 /b/sign-in/t0"]);
  const get = { path, type: "text/html", body: "<p></p>", nav: "1:1" };
  expect(failed(withLoaded([get, lost(path, "1:2")], [{ path, nav: "1:1", html: "<p></p>" }])), "a GET's DOM never covers the POST reply").toEqual(["1:2 /b/sign-in/t0"]);
  expect(failed(withLoaded([lost(path)], [{ path, nav: "1:1", html: "<p></p>" }])), "a non-navigation reply is never excused").toEqual(["- /b/sign-in/t0"]);
  expect(failed(withLoaded([{ ...lost(path, "1:1"), type: "application/json" }], [{ path, nav: "1:1", html: "{}" }])), "JSON is never excused").toEqual(["1:1 /b/sign-in/t0"]);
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
  const phones = canaries("J1").map((c) => c.phone);
  expect(pages.filter((p) => p.error !== undefined).map((p) => `${p.path}: ${p.error ?? ""}`)).toEqual([]);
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
  const loaded: Promise<Loaded>[] = [];
  const stop = recordBusinessPages(page.context(), pages, loaded);
  try {
    await runSentinel("J1", page, browser, control, runSentinelJourney, verifyCheckpoint);
  } finally {
    stop();
  }
  const doms = await Promise.all(loaded);
  scanBusinessPages(withLoaded(await Promise.all(pages), doms));
});
