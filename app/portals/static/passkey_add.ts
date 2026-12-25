// Adding a passkey on the owner's "Sign-in methods" page (SEC-005, SEC-007, D-098). Pressing "Add a
// passkey" POSTs the form's CSRF token to the button's data-route, which answers
// {"challenge": "<row ID>", "options": "<webauthn-rs JSON, base64url binary fields>"}. The script
// asks the browser to make the passkey, writes the answer as JSON into the form's hidden fields and
// submits it. A 401 means the last code is over 5 minutes old, so it goes to the step-up page.
// Every word shown comes from the page; without JavaScript an authenticator app can be added.

type Json = Record<string, unknown>;
interface Known { id: string; type: "public-key" }

function bytesOf(text: string): ArrayBuffer {
  const base64 = text.replace(/-/g, "+").replace(/_/g, "/");
  const padded = base64 + "=".repeat((4 - (base64.length % 4)) % 4);
  return Uint8Array.from(atob(padded), (c) => c.charCodeAt(0)).buffer;
}

function textOf(buffer: ArrayBuffer): string {
  const text = String.fromCharCode(...new Uint8Array(buffer));
  return btoa(text).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function creationOptions(raw: string): PublicKeyCredentialCreationOptions {
  const options = (JSON.parse(raw) as { publicKey: Json }).publicKey;
  const user = options.user as { id: string; name: string; displayName: string };
  const known = (options.excludeCredentials ?? []) as Known[];
  return {
    ...(options as unknown as PublicKeyCredentialCreationOptions),
    challenge: bytesOf(options.challenge as string),
    user: { ...user, id: bytesOf(user.id) },
    excludeCredentials: known.map((c) => ({ type: c.type, id: bytesOf(c.id) })),
  };
}

function answerJson(credential: PublicKeyCredential): string {
  const response = credential.response as AuthenticatorAttestationResponse;
  return JSON.stringify({
    id: credential.id,
    rawId: textOf(credential.rawId),
    type: credential.type,
    extensions: {},
    response: {
      attestationObject: textOf(response.attestationObject),
      clientDataJSON: textOf(response.clientDataJSON),
    },
  });
}

async function addPasskey(button: HTMLButtonElement, form: HTMLFormElement): Promise<void> {
  const answer = document.getElementById("passkey-answer") as HTMLInputElement | null;
  const challenge = document.getElementById("passkey-challenge") as HTMLInputElement | null;
  const { route, stepUp } = button.dataset;
  if (answer === null || challenge === null || route === undefined || stepUp === undefined) {
    return;
  }
  const csrf = new FormData(form).get("csrf");
  const reply = await fetch(route, {
    method: "POST",
    credentials: "same-origin",
    headers: { "Content-Type": "application/x-www-form-urlencoded" },
    body: new URLSearchParams({ csrf: typeof csrf === "string" ? csrf : "" }),
  });
  if (reply.status === 401) {
    window.location.assign(stepUp);
    return;
  }
  if (!reply.ok) {
    throw new Error("no passkey options");
  }
  const issued = (await reply.json()) as { challenge: string; options: string };
  const made = await navigator.credentials.create({ publicKey: creationOptions(issued.options) });
  if (made instanceof PublicKeyCredential) {
    challenge.value = issued.challenge;
    answer.value = answerJson(made);
    form.submit();
  }
}

const button = document.getElementById("add-passkey");
const form = document.getElementById("passkey-form");
const status = document.getElementById("passkey-status");
if (button instanceof HTMLButtonElement && form instanceof HTMLFormElement && status !== null) {
  button.addEventListener("click", () => {
    status.textContent = "";
    const failed = (): void => {
      status.textContent = status.dataset.failed ?? "";
    };
    if ("credentials" in navigator) {
      void addPasskey(button, form).catch(failed);
    } else {
      failed();
    }
  });
}

export {};
