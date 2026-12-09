/// <reference types="node" />
// The /request transcript reflows at 320 px (T637; A11Y-008, A11Y-001, D-6924).
//
// The transcript `ol` is a grid, and its one track used to grow to its widest item, so the full quote
// link of the TXT-032 web line (`https://<domain>/q/<64 hex>`) or any long word widened the page past
// 320 px. The served page holds no transcript before a chat starts, so the list is put into it in the
// browser exactly as app/site/templates/request.html writes it (an `ol` of `.said-ours` and
// `.said-hers` items). At 320, 768 and 1280 px the page must not scroll sideways, no item may be wider
// than its list, and axe reports no violation and no incomplete color-contrast node. A planted control
// puts the old rule back and must overflow at 320 px. Fake data only: the 64 hex characters are made up.
import { readFileSync } from "node:fs";
import type { Page } from "@playwright/test";
import { axeScan, expect, open, test, WIDTHS } from "./fixtures";

const BRAND = JSON.parse(readFileSync("app/core/data/brand.json", "utf8")) as { display_name: string; domain: string };
const DOMAIN = BRAND.domain;
const LINK = `https://${DOMAIN}/q/${"0123456789abcdef".repeat(4)}`;
const WORD = "m".repeat(90);

/** The old rule: one grid track sized to the widest item, and no wrapping of long tokens. */
const OLD_RULE = `ol:has(> .said-ours, > .said-hers) { grid-template-columns: none !important; }
.said-ours, .said-hers { overflow-wrap: normal !important; min-width: auto !important; }`;

/** Puts the transcript in the page as request.html writes it, before the chat form. */
async function addTranscript(page: Page): Promise<void> {
  await page.locator("form.form-card").evaluate((form, [name, link, word]: [string, string, string]) => {
    const ol = document.createElement("ol");
    ol.id = "transcript";
    const lines: [string, string][] = [
      ["said-ours", `${name}: Reply anytime. Your quote link: ${link}`],
      ["said-hers", `You: ${word}`],
    ];
    for (const [cls, text] of lines) {
      const li = document.createElement("li");
      li.className = cls;
      li.textContent = text;
      ol.append(li);
    }
    form.before(ol);
  }, [BRAND.display_name, LINK, WORD]);
}

/** The page's sideways overflow and the widest item's overflow past its list, in pixels. */
async function overflow(page: Page): Promise<{ page: number; item: number }> {
  return page.evaluate(() => {
    const list = (document.querySelector("#transcript") ?? document.body).getBoundingClientRect();
    const wide = Math.max(...[...document.querySelectorAll("#transcript > li")].map((li) => li.getBoundingClientRect().width));
    const root = document.documentElement;
    return { page: root.scrollWidth - root.clientWidth, item: wide - list.width };
  });
}

for (const width of WIDTHS) {
  test(`the /request transcript reflows at ${String(width)} px`, async ({ page }) => {
    await open(page, "/request", width);
    await addTranscript(page);
    const box = await overflow(page);
    expect(box.page, "page scrolls sideways").toBe(0);
    expect(box.item, "item wider than the list").toBeLessThanOrEqual(0);
    const axe = await axeScan(page);
    expect(axe.violations).toEqual([]);
    expect(axe.incomplete.filter((line) => line.startsWith("color-contrast"))).toEqual([]);
  });
}

test("planted control: the old rule overflows at 320 px", async ({ page }) => {
  await open(page, "/request", 320);
  await addTranscript(page);
  await page.evaluate((css) => {
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(css);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  }, OLD_RULE);
  const box = await overflow(page);
  expect(box.page).toBeGreaterThan(0);
  expect(box.item).toBeGreaterThan(0);
});
