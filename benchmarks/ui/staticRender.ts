import assert from "node:assert/strict";
import { createElement as h } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { renderToString, ssrElement } from "solid-js/web";
import { type Frame, frames } from "./src/scene.js";

function react(frame: Frame) {
  return renderToStaticMarkup(
    h(
      "div",
      { role: "tree" },
      h("div", { role: "treeitem", "aria-expanded": frame.expanded, "aria-level": 1 }, "wide/"),
      h(
        "div",
        { "data-part": "window" },
        h(
          "div",
          { "data-part": "content" },
          frame.rows.map((row) =>
            h(
              "div",
              {
                key: row.id,
                role: "treeitem",
                "aria-level": 2,
                "aria-selected": frame.selected === row.id,
                style: { top: `${row.id * 20}px` },
              },
              row.name,
            ),
          ),
        ),
      ),
    ),
  );
}
function solid(frame: Frame) {
  return renderToString(() =>
    ssrElement(
      "div",
      { role: "tree" },
      [
        ssrElement(
          "div",
          { role: "treeitem", "aria-expanded": String(frame.expanded), "aria-level": 1 },
          "wide/",
          false,
        ),
        ssrElement(
          "div",
          { "data-part": "window" },
          ssrElement(
            "div",
            { "data-part": "content" },
            frame.rows.map((row) =>
              ssrElement(
                "div",
                {
                  role: "treeitem",
                  "aria-level": 2,
                  "aria-selected": String(frame.selected === row.id),
                  style: { top: `${row.id * 20}px` },
                },
                row.name,
                false,
              ),
            ),
            false,
          ),
          false,
        ),
      ],
      false,
    ),
  );
}

// All input comes from S3's fixed ASCII file names. No untrusted HTML.
const expected = frames.map(react);
const results = { react: [] as number[], solid: [] as number[] };
for (let i = 0; i < 35; i++) {
  const order = ["react", "solid"] as const;
  for (const name of i % 2 ? [...order].reverse() : order) {
    const begin = performance.now();
    const outputs = frames.map(name === "react" ? react : solid);
    const elapsed = performance.now() - begin;
    for (const [j, html] of outputs.entries()) assert.equal(html, expected[j]);
    if (i >= 5) results[name].push(elapsed);
  }
}
console.log(frames.length, "updates per batch, static HTML only");
for (const [name, samples] of Object.entries(results)) {
  const sorted = samples.toSorted((a, b) => a - b);
  console.log(name, JSON.stringify(samples.map((x) => +x.toFixed(3))));
  console.log(
    "P50/P95/max (ms)",
    ...[0.5, 0.95, 1].map((q) => sorted[Math.ceil(q * samples.length) - 1]?.toFixed(3)),
  );
}
