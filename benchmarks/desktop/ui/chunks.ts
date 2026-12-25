export const partBytes = 512 * 1024;

export async function loadText(
  length: number,
  read: (offset: number) => Promise<ArrayBuffer>,
  signal: AbortSignal,
  start = 0,
) {
  if (!Number.isSafeInteger(length) || length < 1 || length > 40 * partBytes) {
    throw new RangeError("Unsupported fixture length");
  }
  const decoder = new TextDecoder("utf-8", { fatal: true });
  const parts: string[] = [];
  for (let offset = 0; offset < length; offset += partBytes) {
    signal.throwIfAborted();
    const bytes = await read(start + offset);
    signal.throwIfAborted();
    if (
      !(bytes instanceof ArrayBuffer) ||
      bytes.byteLength !== Math.min(length - offset, partBytes)
    ) {
      throw new Error("Missing or incomplete chunk");
    }
    parts.push(decoder.decode(bytes, { stream: true }));
  }
  parts.push(decoder.decode());
  return parts.join("");
}
