export type Input =
  | { type: "paste"; text: string; bracketed: boolean }
  | { type: "keyboard"; data: string }
  | { type: "return" };

export function paste(text: string, bracketed: boolean): Input {
  const normalized = text.replaceAll("\r\n", "\n");
  if (!normalized || new TextEncoder().encode(normalized).length > 16384)
    throw new Error("paste.size");
  for (const char of normalized) {
    const code = char.charCodeAt(0);
    if (char === "\t" || char === "\n") {
      if (!bracketed) throw new Error("paste.mode");
    } else if (code < 32 || (code >= 127 && code <= 159) || code === 0x2028 || code === 0x2029) {
      throw new Error("paste.control");
    }
  }
  return { type: "paste", text: normalized, bracketed };
}

export function keyboard(data: string, enter: boolean): Input {
  if (data === "\r" && enter) return { type: "return" };
  if (!data || /[\r\n]/.test(data)) throw new Error("keyboard.invalid");
  return { type: "keyboard", data };
}
