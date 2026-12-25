import type { ViewUpdate } from "@codemirror/view";
import { invoke } from "@tauri-apps/api/core";
import { classify } from "./keyCommit.js";

type Failure =
  Exclude<ReturnType<typeof classify>, "key"> | "order" | "timeout" | "overlap" | "clock";
type Metric =
  | Failure
  | "keyDown"
  | "commitAt"
  | "ready"
  | "key"
  | "lost"
  | "nextFrame"
  | "firstInput"
  | "refresh"
  | "cancel"
  | "loadFailure"
  | "split"
  | "zoom"
  | "width"
  | "height"
  | "scale"
  | "screenWidth"
  | "screenHeight";
export function report(kind: Metric, value: number, seq = 0) {
  void invoke("observe", { event: { kind, value, seq } }).catch(() => {
    const label = document.querySelector("#keys");
    if (label) label.textContent = "记录中断";
  });
}

export function ready() {
  report("ready", performance.now());
  report("width", window.innerWidth);
  report("height", window.innerHeight);
  report("screenWidth", screen.width);
  report("screenHeight", screen.height);
  report("scale", window.devicePixelRatio);
  let previous = 0;
  let frames = 0;
  function frame(now: number) {
    if (previous) report("refresh", now - previous, ++frames);
    previous = now;
    if (frames < 60) requestAnimationFrame(frame);
  }
  requestAnimationFrame(frame);
}

// An isTrusted keyboard event still needs a human to certify its source.
// A frame callback is NOT a display timestamp. Do not infer PF-1 from it.
export function measureKeys(label: HTMLElement) {
  let seq = 0;
  let committed = 0;
  let lost = 0;
  let pending: { key: "x" | "Backspace"; start: number; seq: number; timer: number } | undefined;
  function count() {
    label.textContent = `按键 ${committed} · 未匹配 ${lost}`;
  }
  function fail(reason: Failure) {
    if (!pending) return;
    window.clearTimeout(pending.timer);
    report("lost", Math.max(0, performance.now() - pending.start), pending.seq);
    report(reason, pending.start, pending.seq);
    pending = undefined;
    lost++;
    count();
  }
  function start(event: KeyboardEvent) {
    if (
      !event.isTrusted ||
      event.isComposing ||
      event.metaKey ||
      event.altKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.repeat ||
      seq >= 500
    )
      return;
    if (event.key !== "x" && event.key !== "Backspace") return;
    fail("overlap");
    const id = ++seq;
    pending = {
      key: event.key,
      start: event.timeStamp,
      seq: id,
      timer: window.setTimeout(() => fail("timeout"), 1500),
    };
    report("keyDown", event.timeStamp, id);
    if (event.key !== (id % 2 === 1 ? "x" : "Backspace")) fail("order");
  }
  function commit(update: ViewUpdate) {
    if (!pending || !update.docChanged) return;
    const now = performance.now();
    const { key, start, seq, timer } = pending;
    const result = classify(
      key,
      update.startState,
      update.changes,
      update.state,
      update.view.hasFocus,
    );
    if (result !== "key") return fail(result);
    if (now < start) return fail("clock");
    window.clearTimeout(timer);
    pending = undefined;
    report("key", now - start, seq);
    report("commitAt", now, seq);
    if (++committed === 1) report("firstInput", now, seq);
    requestAnimationFrame(() => report("nextFrame", performance.now() - start, seq));
    count();
  }
  return { start, commit, abandon: () => fail("blur") };
}
