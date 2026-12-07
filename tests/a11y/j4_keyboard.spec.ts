/// <reference types="node" />
import type { Locator, Page } from "@playwright/test";
import { REVIEWED_INCOMPLETE, TARGETS, WIDTHS, axeScan } from "./fixtures";
import { expect, test } from "../e2e/fixtures";
import type { Driver } from "../e2e/j3";
import { before, begin, closingChecks, restore, step1Retries, step2Suspension, step3Stripe, step4Ai, step5Recover, type Before } from "../e2e/j4";
import { controlSecret } from "../e2e/webserver";
test.use({ controlSecret: controlSecret() });
test.setTimeout(1_500_000);
interface Focus { index: number; next: number; name: string; problems: string[] }
function focusReport(targets: string): Focus {
  // A radio group is one Tab stop: its checked button or, with none checked, its first one (forward Tab).
  const groupStop = (t: HTMLElement): boolean => {
    if (!(t instanceof HTMLInputElement) || t.type !== "radio" || t.checked) return true;
    const scope = t.form ?? document;
    return scope.querySelector(`input[type=radio][name="${t.name}"]:checked`) === null && scope.querySelector(`input[type=radio][name="${t.name}"]`) === t;
  };
  const tabbable = [...document.querySelectorAll<HTMLElement>(targets)].filter(
    (t) => t.tabIndex >= 0 && !t.hasAttribute("disabled") && t.getClientRects().length > 0 && groupStop(t),
  );
  const el = document.activeElement as HTMLElement | null;
  if (el === null || el === document.body) return { index: -1, next: tabbable.length > 0 ? 0 : -1, name: "", problems: [] };
  const index = tabbable.indexOf(el);
  const next = tabbable.findIndex((t) => (el.compareDocumentPosition(t) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0 && !el.contains(t));
  const name = (el.getAttribute("aria-label") ?? el.textContent).trim() || el.id;
  const problems: string[] = [];
  const style = getComputedStyle(el);
  if (style.outlineStyle === "none" && style.boxShadow === "none") problems.push(`${name}: no focus indicator`);
  const box = el.getBoundingClientRect();
  // A box counts as outside only past half a pixel (Chrome scrolls on fractional pixels).
  const out = box.top < -0.5 || box.left < -0.5 || box.bottom > innerHeight + 0.5 || box.right > innerWidth + 0.5;
  if (out) problems.push(`${name}: outside the viewport`);
  const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  const ownLabel = el instanceof HTMLInputElement && [...(el.labels ?? [])].some((label) => hit !== null && label.contains(hit));
  if (hit !== null && hit !== el && !el.contains(hit) && !ownLabel) problems.push(`${name}: covered by <${hit.tagName}>`);
  return { index, next, name, problems };
}
const where = (page: Page): Promise<Focus> => page.evaluate(focusReport, TARGETS);
async function tab(page: Page): Promise<Focus> {
  const was = await where(page);
  await page.keyboard.press("Tab");
  const at = await where(page);
  expect(at.index, `Tab from "${was.name}" reaches the next control in source order`).toBe(was.next);
  expect(at.problems).toEqual([]);
  return at;
}
const focused = (target: Locator, group: boolean): Promise<boolean> =>
  target.evaluate((el, radios) => {
    const at = document.activeElement;
    return at === el || (radios && at instanceof HTMLInputElement && at.type === "radio" && at.name === (el as HTMLInputElement).name && at.form === (el as HTMLInputElement).form);
  }, group);
async function tabTo(target: Locator, group = false): Promise<void> {
  const page = target.page();
  for (let stop = 0; stop < 80; stop += 1) {
    if (await focused(target, group)) return;
    await tab(page);
  }
  throw new Error(`no focus on ${target.toString()} within 80 Tab presses`);
}
async function noTrap(page: Page): Promise<void> {
  let last = -1;
  for (let stop = 0; stop < 120; stop += 1) {
    const at = await tab(page);
    if (at.index === -1) break;
    last = at.index;
  }
  expect((await where(page)).index, "focus left the page after the last control").toBe(-1);
  await page.keyboard.press("Shift+Tab");
  expect((await where(page)).index, "Shift+Tab comes back to the last control").toBe(last);
}
const scanned = new Set<string>();
async function axeOnce(page: Page): Promise<void> {
  const route = new URL(page.url()).pathname.replace(/[0-9a-f-]{36}/, "{pick}");
  if (scanned.has(route)) return;
  scanned.add(route);
  for (const width of WIDTHS) {
    await page.setViewportSize({ width, height: 900 });
    const { violations, incomplete } = await axeScan(page);
    expect(violations, `axe on ${route} at ${String(width)} px`).toEqual([]);
    const ruleOf = (result: string): string => result.split(":")[0] ?? result;
    const unreviewed = incomplete.filter((result) => !REVIEWED_INCOMPLETE.includes(`${ruleOf(result)} on ${route}`));
    expect(unreviewed, `TD-A11Y-01: unreviewed axe incomplete results on ${route} at ${String(width)} px`).toEqual([]);
  }
  await page.setViewportSize({ width: 1280, height: 900 });
  await page.evaluate(() => {
    (document.activeElement as HTMLElement | null)?.blur();
  });
  await noTrap(page);
  await page.keyboard.press("Tab");
}
const KEYBOARD: Driver = {
  async press(target) {
    await axeOnce(target.page());
    await tabTo(target);
    await target.page().keyboard.press("Enter");
  },
  async choose(target) {
    await axeOnce(target.page());
    await tabTo(target, true);
    for (let move = 0; move < 4 && !(await target.isChecked()); move += 1) await target.page().keyboard.press("ArrowDown");
    await expect(target).toBeChecked();
    await expect(target).toBeFocused();
  },
  async type(target, text) {
    await axeOnce(target.page());
    await tabTo(target);
    await target.page().keyboard.type(text);
  },
};
let was: Before | undefined;
test.afterAll(async ({ browser }) => {
  test.setTimeout(180_000); // restore walks the owner's controls back step by step (sign-in, step-up, up to six saves)
  if (was !== undefined) await restore(browser, was);
});
test("A11Y-005 A11Y-021 J4 keyboard-only: retries, suspension, Stripe outage, AI outage, recovery, closing checks; axe at three widths on each page", async ({ page, control }) => {
  await page.setViewportSize({ width: 1280, height: 900 });
  was = before();
  const j = await begin(page, control, KEYBOARD);
  await step1Retries(j);
  await step2Suspension(j);
  await step3Stripe(j);
  await step4Ai(j);
  await step5Recover(j);
  await closingChecks(j);
});
