// Only a pending flag is retained. The snapshot is materialized when the write starts.
export class Checkpoints {
  private timer: ReturnType<typeof setTimeout> | undefined;
  private alarm: ReturnType<typeof setTimeout> | undefined;
  private writing: Promise<void> | undefined;
  private scheduled = false;
  private disposed = false;
  private previous = 0;
  constructor(
    private commit: () => Promise<void>,
    private warn: (error: unknown) => void,
  ) {}
  schedule(force = false) {
    if (this.disposed) return;
    if (!this.scheduled && !this.alarm) this.watch();
    this.scheduled = true;
    if (this.writing) return;
    if (force || !this.previous) {
      this.flush().catch(() => {});
      return;
    }
    this.arm();
  }
  private watch() {
    this.alarm = setTimeout(() => {
      this.alarm = undefined;
      if (!this.disposed) this.warn("service.timeout");
    }, 2000);
  }
  private arm() {
    if (this.timer || this.disposed) return;
    this.timer = setTimeout(
      () => void this.flush().catch(() => {}),
      Math.max(0, 850 - (Date.now() - this.previous)),
    );
  }
  async flush(): Promise<void> {
    clearTimeout(this.timer);
    this.timer = undefined;
    if (this.disposed) return;
    if (this.writing) {
      await this.writing;
      if (this.scheduled) await this.flush();
      return;
    }
    if (!this.scheduled) return;
    this.scheduled = false;
    this.previous = Date.now();
    if (!this.alarm) this.watch();
    this.writing = Promise.resolve().then(this.commit);
    try {
      await this.writing;
    } catch (e) {
      if (!this.disposed) this.warn(e);
      throw e;
    } finally {
      this.writing = undefined;
      clearTimeout(this.alarm);
      this.alarm = undefined;
      if (this.scheduled && !this.disposed) {
        this.watch();
        this.arm();
      }
    }
  }
  stop() {
    this.disposed = true;
    clearTimeout(this.timer);
    clearTimeout(this.alarm);
    this.scheduled = false;
  }
}
