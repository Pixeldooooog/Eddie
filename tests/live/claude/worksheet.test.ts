import { expect, test } from "bun:test";
import { summarize, worksheet } from "../experience.js";

test("AG-7 empty or extra manual evidence cannot count as an official CLI pass", () => {
  const sheet = worksheet("claude");
  expect(summarize("claude", sheet).complete).toBe(false);
  expect(summarize("claude", sheet).untested).toBe(15);
  expect(() => summarize("claude", { ...sheet, transcript: "synthetic" })).toThrow();
  expect(() => summarize("claude", { ...sheet, cliVersion: "/private/location" })).toThrow();
});
