import { expect, test } from "bun:test";
import { keyboard, paste } from "../ui/input.js";

test("AG-2 / AW-2 preserves CRLF text as lines and cannot append Return", () => {
  const line = "订单🍎e\u0301";
  expect(paste(`${line}\r\nend`, true)).toEqual({
    type: "paste",
    text: `${line}\nend`,
    bracketed: true,
  });
  expect(paste("api/orders/handler.go:42-61", false)).toEqual({
    type: "paste",
    text: "api/orders/handler.go:42-61",
    bracketed: false,
  });
  for (const body of ["\r", "\x1b[201~", "\u009b201~", "a\u0000b", "x\u2028y", "中".repeat(6000)]) {
    expect(() => paste(body, true)).toThrow();
  }
  expect(() => paste("a\nb", false)).toThrow("paste.mode");
  expect(() => keyboard("x\r", true)).toThrow();
  expect(() => keyboard("\r", false)).toThrow();
  expect(keyboard("\r", true)).toEqual({ type: "return" });
});
