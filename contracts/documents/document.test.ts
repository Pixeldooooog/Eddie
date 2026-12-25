import { expect, test } from "bun:test";
import sample from "./example.json" with { type: "json" };
import { documentData, opened, saved } from "./index.js";

test("WS-3 document envelope preserves CRLF and rejects incomplete saves", () => {
  expect(documentData(sample)).toBe(true);
  expect(sample.text.length).toBe(6);
  expect(opened({ kind: "text", document: { ...sample, version: 2 } })).toBe(false);
  expect(saved({ ...sample, documentVersion: -1 })).toBe(false);
  expect(saved({ ...sample, disk: {}, documentVersion: 1 })).toBe(false);
});
