import { copyFileSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";

process.chdir(import.meta.dirname);
rmSync("dist", { recursive: true, force: true });
mkdirSync("dist");
const result = await Bun.build({
  entrypoints: ["src/main.ts"],
  naming: "[name].[ext]",
  splitting: true,
  minify: true,
  outdir: "dist",
  target: "browser",
});
if (!result.success) throw new AggregateError(result.logs, "Desktop build failed");
copyFileSync("index.html", "dist/index.html");
copyFileSync("../../node_modules/@xterm/xterm/css/xterm.css", "dist/xterm.css");
writeFileSync(
  "dist/editor.css",
  readdirSync("styles")
    .filter((x) => x.endsWith(".css"))
    .sort((a, b) => Number(b === "shell.css") - Number(a === "shell.css") || a.localeCompare(b))
    .map((x) => readFileSync(`styles/${x}`, "utf8"))
    .join("\n"),
);

// A local RGBA application mark, also used by the internal installation bundle.
function word(value: number) {
  const bytes = Buffer.alloc(4);
  bytes.writeUInt32BE(value);
  return bytes;
}
function chunk(tag: string, payload: Buffer) {
  const bytes = Buffer.concat([Buffer.from(tag), payload]);
  return Buffer.concat([word(payload.length), bytes, word(crc32(bytes))]);
}
function icon(size: number) {
  const stride = size * 4 + 1;
  const pixels = Buffer.alloc(stride * size);
  for (let y = 0; y < size; y++)
    for (let x = 0; x < size; x++) {
      const a = (x + 0.5) / size,
        b = (y + 0.5) / size;
      const round =
        Math.hypot(Math.max(0, Math.abs(a - 0.5) - 0.24), Math.max(0, Math.abs(b - 0.5) - 0.24)) <
        0.21;
      const mark =
        (a > 0.25 && a < 0.37 && b > 0.24 && b < 0.76) ||
        (a > 0.25 && a < 0.73 && ((b > 0.24 && b < 0.35) || (b > 0.65 && b < 0.76)));
      const accent = a > 0.453 && a < 0.68 && b > 0.445 && b < 0.555;
      pixels.set(
        round
          ? mark
            ? [240, 246, 245, 255]
            : accent
              ? [140, 228, 178, 255]
              : [17, 33, 39, 255]
          : [0, 0, 0, 0],
        y * stride + x * 4 + 1,
      );
    }
  return Buffer.concat([
    Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", Buffer.concat([word(size), word(size), Buffer.from([8, 6, 0, 0, 0])])),
    chunk("IDAT", deflateSync(pixels)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
writeFileSync("dist/icon.png", icon(256));
