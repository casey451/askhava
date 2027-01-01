/// <reference types="node" />
// The owner's "Sign-in methods" page in a browser (SEC-005, SEC-007, SEC-043, A11Y-030; D-098,
// D-7675; Hermes L-0437).
//
// The passkey half drives app/portals/static/passkey_add.ts with a software authenticator made
// here (a fake P-256 key, "none" attestation), because a real one only answers on laftly.com: the
// script's request, its decoding of the options, its answer's shape and the submit are the page's
// own, and the server checks the answer in full. Then an authenticator app is added with the key
// the page shows, and one method is removed. What the test adds is taken out afterwards, so the
// other owner specs keep the owner that owner_session.ts made. The refusals are
// tests/integration/tests/owner_factors.rs. Fake data only.
import { createHash, generateKeyPairSync, randomBytes, sign } from "node:crypto";
import type { Page } from "@playwright/test";
import { axeScan } from "../a11y/fixtures";
import { test, expect } from "./fixtures";
import { keyedUrl, psql } from "./keyed";
import { ownerCode, ownerPassword, signInOwner, totpCode } from "./owner_session";

// Two TOTP steps of waiting at most, plus the pages (D-3878).
test.setTimeout(150_000);

const RP = "laftly.com";
const PAGE = "/owner/security";

/** A CBOR head of `major` type for `n` (under 65,536), then `body`. */
function cbor(major: number, n: number, body: Buffer = Buffer.alloc(0)): Buffer {
  const head = n < 24 ? [major + n] : n < 256 ? [major + 24, n] : [major + 25, n >> 8, n & 255];
  return Buffer.concat([Buffer.from(head), body]);
}

const text = (s: string): Buffer => cbor(0x60, s.length, Buffer.from(s));
const bytes = (b: Buffer): Buffer => cbor(0x40, b.length, b);

/** The software authenticator's one key and its credential ID. */
const KEYS = generateKeyPairSync("ec", { namedCurve: "P-256" });
const CREDENTIAL = randomBytes(16);
const rpHash = (): Buffer => createHash("sha256").update(RP).digest();
const clientData = (type: string, challenge: string): Buffer => Buffer.from(JSON.stringify({ type, challenge, origin: `https://${RP}` }));

/** The software authenticator's signature over `challenge` for a step-up, every field base64url. */
function assertion(challenge: string): Record<"id" | "data" | "client" | "signature", string> {
  const data = Buffer.concat([rpHash(), Buffer.from([0x05, 0, 0, 0, 1])]);
  const client = clientData("webauthn.get", challenge);
  const signature = sign("sha256", Buffer.concat([data, createHash("sha256").update(client).digest()]), KEYS.privateKey);
  return { id: CREDENTIAL.toString("base64url"), data: data.toString("base64url"), client: client.toString("base64url"), signature: signature.toString("base64url") };
}

/** The software authenticator's answer to `challenge` (base64url), every field base64url. */
function answer(challenge: string): Record<"id" | "attestation" | "client", string> {
  const { x, y } = KEYS.publicKey.export({ format: "jwk" });
  const point = (part: string | undefined): Buffer => bytes(Buffer.from(part ?? "", "base64url"));
  const key = Buffer.concat([Buffer.from([0xa5, 1, 2, 3, 0x26, 0x20, 1, 0x21]), point(x), Buffer.from([0x22]), point(y)]);
  const id = CREDENTIAL;
  const data = Buffer.concat([rpHash(), Buffer.from([0x45, 0, 0, 0, 0]), Buffer.alloc(16), Buffer.from([0, 16]), id, key]);
  const object = cbor(0xa0, 3, Buffer.concat([text("fmt"), text("none"), text("attStmt"), cbor(0xa0, 0), text("authData"), bytes(data)]));
  return { id: id.toString("base64url"), attestation: object.toString("base64url"), client: clientData("webauthn.create", challenge).toString("base64url") };
}

/** Puts the software authenticator behind `navigator.credentials` on `page`. */
async function softwarePasskey(page: Page): Promise<void> {
  await page.exposeFunction("fakePasskey", answer);
  await page.exposeFunction("fakeAssertion", assertion);
  await page.addInitScript(() => {
    const url = (raw: ArrayBuffer): string => btoa(String.fromCharCode(...new Uint8Array(raw))).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
    const raw = (s: string): ArrayBuffer => Uint8Array.from(atob(s.replace(/-/g, "+").replace(/_/g, "/")), (c) => c.charCodeAt(0)).buffer;
    type Fake = (challenge: string) => Promise<Record<string, string>>;
    const { fakePasskey, fakeAssertion } = window as unknown as { fakePasskey: Fake; fakeAssertion: Fake };
    const credential = (id: string, response: object): PublicKeyCredential =>
      Object.create(PublicKeyCredential.prototype, {
        id: { value: id },
        rawId: { value: raw(id) },
        type: { value: "public-key" },
        response: { value: response },
      }) as PublicKeyCredential;
    navigator.credentials.get = async (options) => {
      const made = await fakeAssertion(url(options?.publicKey?.challenge as ArrayBuffer));
      const response = { authenticatorData: raw(made.data ?? ""), clientDataJSON: raw(made.client ?? ""), signature: raw(made.signature ?? ""), userHandle: null };
      return credential(made.id ?? "", response);
    };
    navigator.credentials.create = async (options) => {
      const made = await fakePasskey(url(options?.publicKey?.challenge as ArrayBuffer));
      const response = { attestationObject: raw(made.attestation ?? ""), clientDataJSON: raw(made.client ?? "") };
      return credential(made.id ?? "", response);
    };
  });
}

/** No axe-core violation at phone and desktop width, in the state named (A11Y-002). */
async function scan(page: Page, state: string): Promise<void> {
  for (const width of [320, 1280]) {
    await page.setViewportSize({ width, height: 900 });
    expect((await axeScan(page)).violations, `${state} at ${String(width)}px`).toEqual([]);
  }
}

test.afterEach(() => {
  psql(`DELETE FROM portals.owner_factor WHERE id NOT IN
    (SELECT id FROM portals.owner_factor ORDER BY created_at, id LIMIT 1);
    UPDATE ops.alert SET resolved_at = now() WHERE kind LIKE 'portals.owner_factor_%' AND resolved_at IS NULL`);
});

test("TD-SEC-06: the owner adds a passkey, steps up with it, adds an authenticator app and removes one", async ({ page }) => {
  await softwarePasskey(page);
  await signInOwner(page);
  await page.getByLabel("Code", { exact: true }).fill(await ownerCode());
  await page.getByRole("button", { name: "Check code" }).click();
  await expect(page.locator("#step-up-done")).toHaveText(/That worked/);
  await page.goto(`${keyedUrl()}/owner/home`);
  await page.locator("#one-factor").getByRole("link", { name: "Add a second sign-in method" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Sign-in methods");
  await expect(page.locator("#too-few")).toContainText("You have only one sign-in method.");
  // The button is visible before the deferred module attaches its click handler.
  await page.waitForLoadState("domcontentloaded");
  await page.getByRole("button", { name: "Add a passkey" }).click();
  const status = page.locator("#security-status");
  await expect(status).toContainText("Added. You now have 2 sign-in methods.");
  await expect(page.getByRole("button", { name: /^Remove the passkey added/ })).toBeVisible();
  await expect(page.locator("#too-few")).toHaveCount(0);
  await scan(page, "two methods");

  psql("UPDATE portals.owner_session SET factor_at = now() - interval '6 minutes'");
  await page.getByRole("button", { name: /^Remove the authenticator app added/ }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Confirm it's you");
  await scan(page, "step-up with a passkey");
  await page.waitForLoadState("domcontentloaded");
  await page.getByRole("button", { name: "Use a passkey instead of a code" }).click();
  await expect(page.locator("#step-up-done")).toHaveText(/That worked/);
  await page.goto(`${keyedUrl()}${PAGE}`);
  await page.getByRole("button", { name: /^Remove the authenticator app added/ }).click();
  await expect(page).toHaveTitle(/^Error: /);
  await expect(page.locator("#error-summary")).toBeFocused();
  await expect(page.locator("#error-summary")).toContainText("You must keep at least two.");
  await scan(page, "refused remove");

  await page.getByRole("button", { name: "Add an authenticator app" }).click();
  await scan(page, "new key");
  const key = (await page.locator("#new-key").innerText()).replaceAll(" ", "");
  await page.getByLabel("6-digit code").fill(totpCode(key, Math.floor(Date.now() / 30_000)));
  await page.getByRole("button", { name: "Confirm" }).click();
  await expect(status).toContainText("Added. You now have 3 sign-in methods.");
  await page.getByRole("button", { name: /^Remove the passkey added/ }).click();
  await expect(status).toContainText("Removed. You now have 2 sign-in methods.");
  await expect(page.getByRole("button", { name: /^Remove the passkey added/ })).toHaveCount(0);
});

test("SEC-043: with an old code the passkey button leads to the step-up page", async ({ page }) => {
  await signInOwner(page);
  await page.goto(`${keyedUrl()}${PAGE}`);
  psql("UPDATE portals.owner_session SET factor_at = now() - interval '6 minutes'");
  await page.waitForLoadState("domcontentloaded");
  await page.getByRole("button", { name: "Add a passkey" }).click();
  await expect(page).toHaveURL(/\/owner\/step-up$/);
});

test("SEC-007: a paper-code session is offered one new method, in words a screen reader gets", async ({ page }) => {
  await signInOwner(page);
  psql(`UPDATE portals.owner_session SET recovery = true, factor_at = 'epoch';
    UPDATE portals.session SET created_at = now() WHERE realm = 'owner'`);
  try {
    await page.goto(`${keyedUrl()}${PAGE}`);
    await expect(page.locator("#recovery")).toContainText("You signed in with a recovery code.");
    await expect(page.getByRole("button", { name: /^Remove/ })).toHaveCount(0);
    await scan(page, "a paper-code session");
    await page.getByRole("button", { name: "Add an authenticator app" }).click();
    await expect(page.getByLabel("A second recovery code")).toBeVisible();
    await scan(page, "a paper-code session's key");
    const key = (await page.locator("#new-key").innerText()).replaceAll(" ", "");
    await page.getByLabel("6-digit code").fill(totpCode(key, Math.floor(Date.now() / 30_000)));
    await page.getByLabel("A second recovery code").fill("fake-code");
    await page.getByRole("button", { name: "Confirm" }).click();
    await expect(page.locator("#error-summary")).toContainText("That recovery code didn't work. Nothing was added.");
    await scan(page, "a refused paper code");
  } finally {
    psql("UPDATE portals.owner_session SET recovery = false");
  }
});

test("SEC-043, D-7686: the owner changes the password; a wrong current password is said beside its field", async ({ page }) => {
  // Every owner spec shares one session and its 5 step-up tries an hour (SEC-020): this one needs two,
  // so it starts with none used. The limit itself is proven in owner_factors.rs.
  psql("DELETE FROM core.rate_limit WHERE bucket LIKE 'portals.owner_step_ups_per_%'");
  await signInOwner(page);
  psql("UPDATE portals.owner_session SET factor_at = now()");
  await page.goto(`${keyedUrl()}${PAGE}`);
  await page.getByRole("link", { name: "Change your password" }).click();
  await expect(page.getByRole("heading", { level: 1 })).toHaveText("Change your password");
  await scan(page, "password form");
  const next = `fake new ${randomBytes(12).toString("hex")}`;
  const change = async (current: string, again: string): Promise<void> => {
    await page.getByLabel("Current password").fill(current);
    await page.getByLabel("New password", { exact: true }).fill(next);
    await page.getByLabel("Type the new password again").fill(again);
    await page.getByRole("button", { name: "Change password" }).click();
  };
  await change("fake wrong pass phrase", next);
  await expect(page).toHaveTitle(/^Error: /);
  await expect(page.locator("#error-summary")).toBeFocused();
  await page.getByRole("link", { name: "The current password is wrong." }).click();
  await expect(page.getByLabel("Current password")).toBeFocused();
  await scan(page, "wrong current password");

  // The other owner specs keep the password owner_session.ts made.
  const kept = psql("SELECT password_hash FROM portals.owner");
  try {
    await change(ownerPassword(), next);
    await expect(page.locator("#password-status")).toHaveText("Password changed. Every other device was signed out.");
    await scan(page, "password changed");
  } finally {
    psql(`UPDATE portals.owner SET password_hash = '${kept}';
      UPDATE ops.alert SET resolved_at = now() WHERE kind = 'portals.owner_password_changed' AND resolved_at IS NULL`);
  }
  psql("UPDATE portals.owner_session SET recovery = true, factor_at = now() - interval '6 minutes'");
  await page.goto(`${keyedUrl()}/owner/security/password`);
  await expect(page.locator("#recovery")).toContainText("You signed in with a recovery code.");
  await expect(page.getByLabel("Current password")).toHaveCount(0);
  await scan(page, "password page after a recovery code");
  psql("UPDATE portals.owner_session SET recovery = false");
});
