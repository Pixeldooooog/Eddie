import { expect, test } from "bun:test";
import { packs } from "../../../contracts/languages/index.js";
import roots from "./roots.json" with { type: "json" };
import samples from "./samples.json" with { type: "json" };

test("LS-1 every declared pack has an isolated example even when all SDKs are absent", () => {
  expect(new Set(samples.map((row) => row.language))).toEqual(new Set(packs.map((p) => p.id)));
  for (const row of samples) {
    expect(row.text.length).toBeGreaterThan(0);
    const pack = packs.find((p) => p.id === row.language);
    expect(Boolean(pack)).toBe(true);
    if (row.language !== "plaintext" && !row.text.startsWith("#!"))
      expect(
        pack?.filenames.includes(row.path.toLowerCase()) ||
          pack?.extensions.includes(row.path.split(".").at(-1) ?? ""),
      ).toBe(true);
  }
});
test("LS-2 same names map to independent roots and templates", () => {
  const [a, b] = roots;
  expect(a?.files["src/订单.go"]).not.toBe(b?.files["src/订单.go"]);
  expect(a?.files["web/Order.ts"]).not.toBe(b?.files["web/Order.ts"]);
  expect(a?.files["web/component.vue"]).toContain("script setup");
});
