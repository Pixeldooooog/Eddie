export class SearchEpoch {
  private serial = 0;
  private id = "";
  next(root: string, generation: number) {
    this.id = `${root}:${generation}:${++this.serial}`;
    return this.id;
  }
  active(id: string, root: string, generation: number) {
    return id === this.id && id === `${root}:${generation}:${this.serial}`;
  }
  cancel() {
    this.id = "";
  }
}
