import { expect, test } from "bun:test";
import { loadText, partBytes } from "../ui/chunks.js";

test("WS-4 cancels at a chunk boundary and never returns obsolete content", async () => {
  const controller = new AbortController();
  let reads = 0;
  const load = loadText(
    partBytes * 40,
    async () => {
      reads++;
      controller.abort();
      return new ArrayBuffer(partBytes);
    },
    controller.signal,
  );
  await expect(load).rejects.toThrow(/abort/i);
  expect(reads).toBe(1);
});

test("WS-4 refuses truncated, oversized, and invalid UTF-8 responses", async () => {
  const signal = new AbortController().signal;
  for (const response of [
    new ArrayBuffer(1),
    new ArrayBuffer(3),
    Uint8Array.of(0xc3, 0x28).buffer,
  ]) {
    await expect(loadText(2, async () => response, signal)).rejects.toThrow();
  }
});

test("R6 handles split UTF-8 and keeps the entire 20 MiB line", async () => {
  const expected = `${" ".repeat(partBytes - 1)}🍎${"x".repeat(partBytes * 39 - 3 - 14)}EDDIE_JSON_END`;
  const bytes = new TextEncoder().encode(expected);
  expect(bytes.byteLength).toBe(20 * 1024 ** 2);
  const offsets: number[] = [];
  const text = await loadText(
    bytes.byteLength,
    async (offset) => {
      offsets.push(offset);
      return bytes.slice(offset, offset + partBytes).buffer;
    },
    new AbortController().signal,
  );
  expect(text).toBe(expected);
  expect(offsets).toEqual(Array.from({ length: 40 }, (_, i) => i * partBytes));
});
