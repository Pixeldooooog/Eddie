// Opt-in measurement build only. Never retain keys, paths, or output bytes.
const timings = new Map();
const pending = new Map();
let bytes = 0;
function log(kind, start, ok = true) {
  if (!timings.has(kind)) timings.set(kind, []);
  const rows = timings.get(kind);
  if (rows.length < 10000) rows.push(ok ? performance.now() - start : null);
}
function begin(kind) {
  if (pending.has(kind)) end(kind, false);
  const alarm = setTimeout(() => end(kind, false), 5000);
  pending.set(kind, { at: performance.now(), alarm });
}
function end(kind, ok = true) {
  const row = pending.get(kind);
  if (!row) return;
  pending.delete(kind);
  clearTimeout(row.alarm);
  log(kind, row.at, ok);
  if (ok)
    requestAnimationFrame(() =>
      requestAnimationFrame(() => log(kind + "FrameProxy", row.at, document.hasFocus())),
    );
}
let first = true;
window.addEventListener(
  "keydown",
  (e) => {
    if (
      e.target.closest?.(".cm-content") &&
      !e.isComposing &&
      !e.metaKey &&
      !e.ctrlKey &&
      (e.key.length === 1 || e.key === "Backspace")
    )
      begin("input");
  },
  true,
);
window.addEventListener(
  "click",
  (e) => {
    if (e.target.closest?.(".document-tab:not(.selected)")) begin("switch");
  },
  true,
);
window.addEventListener(
  "input",
  (e) => {
    if (e.target.matches?.("#section-search input[data-focus]")) begin("search");
  },
  true,
);
window.addEventListener("blur", () => {
  for (const key of pending.keys()) end(key, false);
});
window.addEventListener("eddie-commit", () => {
  if (first) {
    first = false;
    log("navigationToEdit", 0);
  }
  end("input");
});
window.addEventListener("eddie-term", (e) => {
  bytes += e.detail.size;
  log("terminalWrite", e.detail.start);
});
new MutationObserver(() => {
  if (document.querySelector(".cm-focused .cm-line")) end("switch");
  if (document.querySelector('.matches [role="option"]')) end("search");
}).observe(document.body, { childList: true, subtree: true });
window.addEventListener("keydown", (e) => {
  if (!(e.ctrlKey && e.shiftKey && e.code === "KeyM")) return;
  const dialog = document.createElement("dialog");
  const pre = document.createElement("textarea");
  pre.rows = 16;
  pre.cols = 60;
  pre.readOnly = true;
  pre.value = JSON.stringify({ bytes, measurements: Object.fromEntries(timings) });
  dialog.append(pre);
  document.body.append(dialog);
  dialog.onclose = () => dialog.remove();
  dialog.showModal();
  pre.select();
});
