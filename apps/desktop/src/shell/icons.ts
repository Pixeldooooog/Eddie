const shapes = {
  left: "M3 4h18v16H3z M9 4v16",
  assistant: "M3 4h18v16H3z M15 4v16",
  bottom: "M3 4h18v16H3z M3 14h18",
  folder: "M3 19V5h6l2 2h10v12z",
  file: "M5 3h9l5 5v13H5z M14 3v6h5",
  close: "M6 6l12 12M18 6 6 18",
  add: "M5 12h14 M12 5v14",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6",
  command: "M9 9H6a3 3 0 1 1 3-3v12a3 3 0 1 1-3-3h12a3 3 0 1 1-3 3V6a3 3 0 1 1 3 3z",
  settings:
    "M3 7h4m6 0h8M3 17h9m6 0h3M13 7a3 3 0 1 1-6 0 3 3 0 0 1 6 0M18 17a3 3 0 1 1-6 0 3 3 0 0 1 6 0",
  branch:
    "M6 3v13m0 0c0-7 12-1 12-8M9 19a3 3 0 1 0-6 0 3 3 0 1 0 6 0M21 5a3 3 0 1 0-6 0 3 3 0 1 0 6 0",
  terminal: "m4 6 6 6-6 6m9 0h7",
  split: "M3 4h18v16H3z M12 4v16",
  back: "m10 5-7 7 7 7 M4 12h16",
  forward: "m14 5 7 7-7 7 M20 12H4",
  chevron: "m9 5 7 7-7 7",
  arrow: "m5 9 7 7 7-7",
  check: "m4 13 5 5L20 6",
  target: "M20 12a8 8 0 1 1-16 0 8 8 0 1 1 16 0M12 1v5m0 12v5M1 12h5m12 0h5",
  more: "M5 12h.5m6.5 0h.5m6.5 0h.5",
  refresh: "M20 11A8 8 0 1 0 19 16M20 5v6h-6",
  shield: "m12 2 8 4v6q-1 6-8 10-7-4-8-10V6z M8 12l3 3 5-6",
  history: "M4 11a8 8 0 1 1 1 6M4 5v6h6m2-4v5l4 2",
  copy: "M8 8h12v13H8z M15 5V3H3v13h2",
  play: "M6 4v16l14-8z",
  stop: "M5 5h14v14H5z",
  pin: "m8 3 13 13m-5-5-5 5H5L3 18l3 3 2-2 8-8m-4 1-8 8",
  edit: "M4 20l1-5L17 3l4 4L9 19z M14 6l4 4",
  panel: "m4 7 4 4-4 4m8 1h7M2 3h20v18H2z",
  send: "m3 4 18 8-18 8 3-8z M6 12h14",
  theme: "M20 15a9 9 0 1 1-11-11A9 9 0 0 0 20 15z",
};
export type Icon = keyof typeof shapes;
export function icon(name: Icon, size = 16) {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  for (const [key, value] of Object.entries({
    viewBox: "0 0 24 24",
    width: size,
    height: size,
    fill: "none",
    stroke: "currentColor",
    "stroke-width": name === "more" ? "3" : "1.65",
    "stroke-linejoin": "round",
    "stroke-linecap": "round",
    "aria-hidden": "true",
  })) {
    svg.setAttribute(key, String(value));
  }
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", shapes[name]);
  svg.append(path);
  return svg;
}
