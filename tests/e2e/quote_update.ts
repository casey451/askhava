// TXT-017, TXT-025: shared by the J1 and J2 browser journeys. Fake data only.
import { expect } from "@playwright/test";
import type { Control } from "./fixtures";
import { psql } from "./keyed";

/**
 * TXT-017, TXT-025: the count update waits out the 3-hour gap and quiet hours as re-queued (Held)
 * runs; the clock moves forward only to each. With no open run left (the update was not held, or
 * its last run already ended, D-6849), `notice` polls for the text that run queued.
 */
export async function settleQuoteUpdate(j: { job: string; control: Control }): Promise<void> {
  const open = `FROM core.task WHERE kind='quotes.count_update' AND payload->>'job'='${j.job}' AND done_at IS NULL AND dead_at IS NULL`;
  for (let n = 0; n < 3; n += 1) {
    const runAt = psql(`SELECT min(run_at) ${open}`);
    if (runAt === "") break;
    const wait = Math.ceil((Date.parse(runAt) - Date.parse(await j.control.now())) / 1000);
    if (wait > 0) await j.control.advanceClock(wait + 1);
    await expect.poll(() => psql(`SELECT count(*) ${open} AND run_at <= '${runAt}'`), { timeout: 60_000 }).toBe("0");
  }
}
