import type { Open } from "../explorer/branches.js";
import { keyOf } from "../explorer/branches.js";
export class Navigation {
  private previous: Open[] = [];
  private following: Open[] = [];
  private closed: Open[] = [];
  push(before: Open | undefined, next: Open) {
    if (!before || (keyOf(before) === keyOf(next) && next.line === undefined)) return;
    this.save(this.previous, before);
    this.following = [];
  }
  private save(stack: Open[], item: Open) {
    stack.push(item);
    if (stack.length > 120) stack.shift();
  }
  step(back: boolean, current: Open | undefined) {
    const source = back ? this.previous : this.following;
    const destination = back ? this.following : this.previous;
    const item = source.pop();
    if (item && current) this.save(destination, current);
    return item;
  }
  remember(item: Open) {
    this.save(this.closed, item);
  }
  reopen() {
    return this.closed.pop();
  }
  clear() {
    this.previous = [];
    this.following = [];
    this.closed = [];
  }
}
