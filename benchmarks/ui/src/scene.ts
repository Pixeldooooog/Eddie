type State = { first: number; selected: number; expanded: boolean };
export type Row = { id: number; name: string };
export type Frame = State & { rows: readonly Row[] };
export type Mount = (root: HTMLElement) => { commit: (next: Frame) => void; dispose: () => void };

const files = Array.from({ length: 10_000 }, (_, id) => ({
  id,
  name: `order-${String(id).padStart(5, "0")}.ts`,
}));
export function visible(state: State): Frame {
  const first = Math.min(files.length - 32, Math.max(0, state.first));
  return { ...state, first, rows: state.expanded ? files.slice(first, first + 32) : [] };
}
export const start = visible({ first: 0, selected: 0, expanded: false });
export const frames: Frame[] = [];
for (let step = 0; step < 60; step++) {
  const first = step < 30 ? step * 5 : Math.floor(((step - 29) * 9968) / 30);
  const selected = step === 59 ? 9999 : first + 12;
  frames.push(visible({ first, selected: first, expanded: true }));
  frames.push(visible({ first, selected, expanded: true }));
  if (step % 10 === 9) {
    frames.push(
      visible({ first, selected, expanded: false }),
      visible({ first, selected, expanded: true }),
    );
  }
}
