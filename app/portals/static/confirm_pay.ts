// The business Confirm page's card step (T224; FEE-014, FEE-016, FEE-047, PICK-021, PICK-022,
// TD-FEE-25, D-1479). Stripe.js, loaded only on this page from js.stripe.com, mounts the card field
// in `#card-element`, so card data goes to Stripe and never to Ask Hava. A press turns the card into
// a `pm_…` ID, posts it with the form's one-time press ID, and writes the server's answer into the
// page at once: a decline in the alert region, with the next press ID the server gave (the next
// attempt key, FEE-016); a bank approval through Stripe's in-page 3-D Secure step; an over-limit
// end with the portal link (FEE-041); a card change that needs a code first links the step-up page
// under its own label (SEC-038, T541). After the bank step the page never shows a success of its
// own: an error or a cancel shows the try-again line, and a finished step shows "Checking with
// your bank" until the server, asked with a GET of the form's own address for JSON, gives the
// attempt's state in the press reply's shape (D-3813). A $0 Confirm (the form's `data-paid="no"`) posts no card
// unless the save box is ticked (FEE-045, D-465). A failed post shows a try-again line; pressing
// again reuses the same press ID, so the server answers from the same attempt. Nothing here
// decides a payment: the release waits on Stripe's signed webhook (PICK-022). The fee is the
// server's, read from the button, never sent. The button stays enabled; the server handles a
// repeated press ID (A11Y-031). Overlapping presses share one in-flight attempt, including
// the bank prompt and state read. Fake data only in tests.

interface StripeCard {
  mount(selector: string): void;
}

interface StripeElements {
  create(kind: "card"): StripeCard;
}

interface StripeResult {
  paymentMethod?: { id: string };
  error?: { type?: string; message?: string };
}

interface StripeClient {
  elements(): StripeElements;
  createPaymentMethod(options: { type: "card"; card: StripeCard }): Promise<StripeResult>;
  handleNextAction(options: { clientSecret: string }): Promise<StripeResult>;
}

/** The server's answer to one press (`portals::api::PressReply`). */
interface PressReply {
  state: string;
  message: string;
  next_press: string | null;
  client_secret?: string;
  link?: string;
  link_label?: string;
}

type StripeFactory = (key: string) => StripeClient;

interface CardEntry {
  stripe: StripeClient;
  card: StripeCard;
}

const CARD_UNAVAILABLE = "We couldn't load the card form. Reload this page to try again.";

function field(form: HTMLFormElement, name: string): HTMLInputElement | null {
  const found = form.elements.namedItem(name);
  return found instanceof HTMLInputElement ? found : null;
}

function say(id: string, words: string): void {
  const region = document.getElementById(id);
  if (region !== null) region.textContent = words;
}

const TRY_AGAIN = "We couldn't get an answer. Check your connection and press the button again.";
const CARD_FIELDS = "Check the card number, expiry date and security code, then press the button again.";

/** The server's answer in the press reply's shape, or `null` when there is none to trust. */
async function answer(reply: Promise<Response>): Promise<PressReply | null> {
  try {
    const got = await reply;
    if (!got.ok) return null;
    const read = (await got.json()) as Partial<PressReply> | null;
    if (typeof read?.state !== "string" || typeof read.message !== "string") return null;
    return { next_press: null, ...read } as PressReply;
  } catch {
    return null;
  }
}

/** Capture the press ID and save choice before waiting for Stripe (FEE-016, L-0572). */
function pressBody(form: HTMLFormElement): URLSearchParams {
  const body = new URLSearchParams();
  for (const [name, value] of new FormData(form)) {
    if (typeof value === "string") body.append(name, value);
  }
  return body;
}

function send(form: HTMLFormElement, body: URLSearchParams): Promise<PressReply | null> {
  return answer(fetch(form.action, { method: "POST", body, headers: { accept: "application/json" } }));
}

/** The attempt's state from the server, after the bank step: no new attempt, no card (D-3813). */
function askState(form: HTMLFormElement): Promise<PressReply | null> {
  return answer(fetch(form.action, { method: "GET", headers: { accept: "application/json" } }));
}

/** The reply's words and its link, under the reply's own label or "Go to your portal" (T541). */
function sayWithLink(words: string, href: string, label: string | undefined): void {
  const region = document.getElementById("confirm-status");
  if (region === null) return;
  region.textContent = `${words} `;
  const link = document.createElement("a");
  link.href = href;
  link.textContent = label ?? "Go to your portal";
  region.append(link);
}

const CHECKING = "Checking with your bank. Stay on this page for the answer.";

function write(form: HTMLFormElement, reply: PressReply): void {
  const press = field(form, "press");
  if (typeof reply.next_press === "string" && press !== null) press.value = reply.next_press;
  if (typeof reply.link === "string") {
    // The code request renders this form at /confirm/code. Review the fee at the form's GET.
    const href = reply.link === "./confirm" ? form.action : reply.link;
    sayWithLink(reply.message, href, reply.link_label);
    return;
  }
  say(reply.state === "declined" ? "confirm-error" : "confirm-status", reply.message);
}

/** Stripe's 3-D Secure step, then the server's word on the attempt, never the browser's (PICK-022). */
async function checkWithBank(stripe: StripeClient, form: HTMLFormElement, secret: string): Promise<void> {
  const checked = await stripe.handleNextAction({ clientSecret: secret }).catch((): StripeResult => ({ error: {} }));
  if (checked.error !== undefined) {
    say("confirm-status", "");
    say("confirm-error", TRY_AGAIN);
    return;
  }
  say("confirm-status", CHECKING);
  const state = await askState(form);
  if (state === null) {
    say("confirm-status", "");
    say("confirm-error", TRY_AGAIN);
    return;
  }
  write(form, state);
}

async function show(stripe: StripeClient | undefined, form: HTMLFormElement, reply: PressReply | null): Promise<void> {
  if (reply === null) {
    say("confirm-error", TRY_AGAIN);
    return;
  }
  if (reply.state === "approve" && typeof reply.client_secret === "string") {
    if (stripe === undefined) {
      say("confirm-error", CARD_UNAVAILABLE);
      return;
    }
    write(form, reply);
    await checkWithBank(stripe, form, reply.client_secret);
    return;
  }
  write(form, reply);
}

/** A card is made only when a fee is due or the save box is ticked (FEE-014, FEE-045). */
function needsCard(form: HTMLFormElement): boolean {
  return form.dataset.paid !== "no" || field(form, "save_card")?.checked === true;
}

async function press(entry: CardEntry | null, form: HTMLFormElement): Promise<void> {
  const body = pressBody(form);
  body.set("payment_method", "");
  if (needsCard(form)) {
    if (entry === null) {
      say("confirm-error", CARD_UNAVAILABLE);
      return;
    }
    const { stripe, card } = entry;
    // L-0574: a rejection is a connection failure, not bad card details. Field guidance is for
    // Stripe's validation_error and card_error; never show the provider's own message.
    const made = await stripe.createPaymentMethod({ type: "card", card });
    if (made.paymentMethod === undefined) {
      const cardFault = made.error?.type === "validation_error" || made.error?.type === "card_error";
      say("confirm-error", cardFault ? CARD_FIELDS : TRY_AGAIN);
      return;
    }
    body.set("payment_method", made.paymentMethod.id);
  }
  await show(entry?.stripe, form, await send(form, body));
}

const pending = new WeakSet<HTMLFormElement>();

/** A11Y-031: keep focus and the button enabled. A retry requires a new press after this one settles. */
async function submit(form: HTMLFormElement, run: () => Promise<void>): Promise<void> {
  if (pending.has(form)) return;
  pending.add(form);
  try {
    say("confirm-error", "");
    say("confirm-status", "Sending your confirmation. Stay on this page.");
    await run();
  } catch {
    say("confirm-error", TRY_AGAIN);
  } finally {
    pending.delete(form);
    if (document.getElementById("confirm-error")?.textContent) say("confirm-status", "");
  }
}

/** Mounting can fail even when Stripe.js loaded. Only expose a mounted card. */
function mountCard(form: HTMLFormElement): CardEntry | null {
  try {
    const factory = (window as unknown as { Stripe?: StripeFactory }).Stripe;
    const key = form.dataset.stripeKey;
    if (factory === undefined || !key) return null;
    const stripe = factory(key);
    const card = stripe.elements().create("card");
    card.mount("#card-element");
    return { stripe, card };
  } catch {
    return null;
  }
}

/** FEE-014, FEE-045: handle the JSON response in-page even without Stripe.js.
 * Only a $0 confirmation with no save request can proceed without the card form. */
function start(): void {
  const form = document.getElementById("confirm-form");
  if (!(form instanceof HTMLFormElement)) return;
  let entry: CardEntry | null = null;
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    void submit(form, () => press(entry, form));
  });
  entry = mountCard(form);
  if (entry === null && needsCard(form)) say("confirm-error", CARD_UNAVAILABLE);
}

start();
