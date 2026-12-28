// The quote page's live list (PICK-009, A11Y-033). While the job is live it fetches this
// same page every 30 seconds, adds each quote it has not shown yet at the end of the list, swaps a
// card that became "no longer available", whose Pick form came or went or whose quote was edited
// or withdrawn (PICK-051), and writes one short line per batch into the status region (new, edited
// and unavailable quotes together), never one line per quote. Every word it writes comes from the page's own data attributes, so
// the words stay in the template. Without JavaScript the page works the same on a reload. A card
// imported after load loses its `rise` class first, so it appears with no motion (WEB-029).

const POLL_MS = 30_000;
// Larger values overflow the signed 32-bit browser timer and can retry immediately.
const MAX_TIMER_MS = 2_147_483_647;

function byNumber(list: HTMLElement): Map<string, Element> {
  const found = new Map<string, Element>();
  for (const item of Array.from(list.children)) {
    const n = item.getAttribute("data-number");
    if (n !== null) {
      found.set(n, item);
    }
  }
  return found;
}

interface Batch {
  added: number;
  edited: number;
  gone: number;
}

// A card is replaced when its quote became unavailable or withdrawn, its Pick form came or went
// (data-pickable), so a closed job loses its Pick buttons on the same fetch, or the business
// edited it (data-updated, PICK-051).
function changed(old: Element, item: Element): boolean {
  return ["data-available", "data-pickable", "data-updated"].some(
    (name) => old.getAttribute(name) !== item.getAttribute(name),
  );
}

function still(item: Element): Element {
  const copy = document.importNode(item, true);
  copy.classList.remove("rise");
  return copy;
}

// PICK-053: tier_value binds the package position, name and price. Keep the choice
// only if all three still match on the same business's card.
function keepPackage(old: Element, replacement: Element): void {
  const choice = old.querySelector<HTMLInputElement>('input[name="tier"]:checked');
  const business = old.querySelector<HTMLInputElement>('input[name="business"]');
  if (!choice || !business || business.value !== replacement.querySelector<HTMLInputElement>('input[name="business"]')?.value) {
    return;
  }
  for (const radio of Array.from(replacement.querySelectorAll<HTMLInputElement>('input[name="tier"]'))) {
    if (radio.value === choice.value) {
      radio.checked = true;
    }
  }
}

function merge(list: HTMLElement, fresh: Element): Batch {
  const shown = byNumber(list);
  const batch: Batch = { added: 0, edited: 0, gone: 0 };
  for (const item of Array.from(fresh.children)) {
    const n = item.getAttribute("data-number");
    if (n === null) {
      continue;
    }
    const old = shown.get(n);
    if (old === undefined) {
      list.append(still(item));
      batch.added += 1;
    } else if (changed(old, item)) {
      const wasOpen = old.getAttribute("data-available") === "true";
      if (wasOpen && item.getAttribute("data-available") === "false") {
        batch.gone += 1;
      } else if (item.getAttribute("data-available") === "true" && old.getAttribute("data-updated") !== item.getAttribute("data-updated")) {
        batch.edited += 1;
      }
      const focused = old.contains(document.activeElement);
      const replacement = still(item);
      keepPackage(old, replacement);
      old.replaceWith(replacement);
      // An edit can change the offer or remove the Pick button. Read the new card first.
      if (focused && replacement instanceof HTMLElement) {
        replacement.focus();
      }
    }
  }
  return batch;
}

function words(one: string | undefined, many: string | undefined, count: number): string {
  if (count === 0) {
    return "";
  }
  if (count === 1) {
    return one ?? "";
  }
  return (many ?? "").replace("{n}", String(count));
}

// One status line per batch (A11Y-033): include edits even when no quotes arrived.
function summary(status: HTMLElement, batch: Batch): string {
  const d = status.dataset;
  return [
    words(d.one, d.many, batch.added),
    words(d.editedOne, d.editedMany, batch.edited),
    words(d.goneOne, d.goneMany, batch.gone),
  ]
    .filter((part) => part !== "")
    .join(" ");
}

// A temporary failure leaves the last good list alone. Honor Retry-After in
// seconds or as an HTTP date, never polling faster than the usual cadence.
function retryDelay(response: Response): number | null {
  const code = response.status;
  if (code !== 408 && code !== 429 && code < 500) {
    return null;
  }
  const hint = response.headers.get("Retry-After")?.trim();
  if (!hint) {
    return POLL_MS;
  }
  const delay = /^\d+$/u.test(hint) ? Number(hint) * 1000 : Date.parse(hint) - Date.now();
  return Number.isNaN(delay) ? POLL_MS : Math.min(MAX_TIMER_MS, Math.max(POLL_MS, delay));
}

// Return the next delay, or null when the job is final or this page no longer applies.
async function refresh(list: HTMLElement, status: HTMLElement): Promise<number | null> {
  const response = await fetch(window.location.href, {
    credentials: "same-origin",
    cache: "no-store",
    headers: { Accept: "text/html" },
  });
  if (response.redirected) {
    return null;
  }
  if (!response.ok) {
    return retryDelay(response);
  }
  const page = new DOMParser().parseFromString(await response.text(), "text/html");
  const fresh = page.getElementById("quotes");
  if (fresh === null) {
    return null;
  }
  // This merge runs on every fetch, including the last one that finds the job no longer live,
  // so the final state is shown before polling stops.
  const batch = merge(list, fresh);
  const live = fresh.getAttribute("data-live") === "true";
  if (batch.added > 0 || !live) {
    document.getElementById("no-quotes")?.remove();
  }
  if (!live) {
    document.getElementById("close-request")?.remove();
    document.getElementById("updates")?.remove();
  }
  // Announce an empty request closing in the same status region as new quotes.
  const closed = live ? null : page.getElementById("no-quotes");
  const line = closed?.textContent ?? summary(status, batch);
  if (line !== "") {
    status.textContent = line;
  }
  list.dataset.live = String(live);
  return live ? POLL_MS : null;
}

function start(): void {
  const list = document.getElementById("quotes");
  const status = document.getElementById("quote-status");
  if (list === null || status === null || list.dataset.live !== "true") {
    return;
  }
  const tick = (): void => {
    refresh(list, status).then(
      (delay) => {
        if (delay !== null) {
          window.setTimeout(tick, delay);
        }
      },
      () => window.setTimeout(tick, POLL_MS),
    );
  };
  window.setTimeout(tick, POLL_MS);
}

start();

export {};
