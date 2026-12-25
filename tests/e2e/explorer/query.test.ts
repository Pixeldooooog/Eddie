import { expect, test } from "bun:test";
import { SearchEpoch } from "../../../apps/desktop/src/search/epoch.js";

test("WS-4 cancelled or slower queries cannot overwrite another root or revision", () => {
  const epoch = new SearchEpoch();
  const slow = epoch.next("shop", 1);
  const latest = epoch.next("shop", 1);
  expect(epoch.active(slow, "shop", 1)).toBe(false);
  expect(epoch.active(latest, "shop", 2)).toBe(false);
  expect(epoch.active(latest, "other", 1)).toBe(false);
  expect(epoch.active(latest, "shop", 1)).toBe(true);
  epoch.cancel();
  expect(epoch.active(latest, "shop", 1)).toBe(false);
});
