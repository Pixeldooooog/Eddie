import { expect, test } from "bun:test";
import { Checkpoints } from "../../src/recovery/queue.js";

test("R24 one in flight, latest only, a flush waits for the final acknowledgment", async () => {
  let release = () => {};
  const block = new Promise<void>((resolve) => {
    release = resolve;
  });
  const saved: number[] = [];
  let value = 1;
  const q = new Checkpoints(
    async () => {
      saved.push(value);
      await block;
    },
    () => {
      throw Error("unexpected");
    },
  );
  q.schedule();
  await Promise.resolve();
  for (value = 2; value < 99; value++) q.schedule();
  expect(saved).toEqual([1]);
  release();
  await q.flush();
  expect(saved).toEqual([1, 99]);
  q.stop();
  q.schedule(true);
  expect(saved).toHaveLength(2);
});
test("R24 failed checkpoint alerts and explicit retry commits", async () => {
  let runs = 0;
  let alerts = 0;
  const q = new Checkpoints(
    async () => {
      if (!runs++) throw "save.incomplete";
    },
    () => {
      alerts++;
    },
  );
  q.schedule();
  await q.flush().catch(() => {});
  expect(alerts).toBe(1);
  q.schedule(true);
  await q.flush();
  expect(runs).toBe(2);
  q.stop();
});
