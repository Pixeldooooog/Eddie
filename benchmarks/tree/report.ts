import { readFileSync } from "node:fs";

const data = JSON.parse(readFileSync(0, "utf8")) as {
  rootUs: number[];
  allPagesUs: number[];
  memoryBytes: ([number, number] | null)[];
  firstNameUs: [number, number];
  warmNameUs: [number, number][];
  text: unknown;
};
function stats(values: number[], scale = 1000) {
  const sorted = values.toSorted((a, b) => a - b);
  const value = (n: number) =>
    Number(((sorted[Math.ceil(n * values.length) - 1] ?? 0) / scale).toFixed(3));
  return { n: values.length, median: value(0.5), p95: value(0.95), max: value(1) };
}
for (const [name, dataSet] of Object.entries({
  root: data.rootUs,
  allPages: data.allPagesUs,
  warmFirst: data.warmNameUs.map((v) => v[0]),
  warmDone: data.warmNameUs.map((v) => v[1]),
}))
  console.log(name, stats(dataSet));
console.log("cold name us", data.firstNameUs, "text", data.text);
console.log(
  "first, after 1, after 100 bytes",
  data.memoryBytes[0],
  data.memoryBytes[1],
  data.memoryBytes.at(-1),
);
for (const pos of [0, 1] as const)
  console.log(
    pos ? "rss" : "footprint",
    stats(
      data.memoryBytes.flatMap((row) => (row ? [row[pos]] : [])),
      1024 ** 2,
    ),
  );
