/** Tabs all have the same size, so each of them fills one of the slots `0`, `stride`, `2 * stride`… */
export interface Slots {
  count: number;
  /** Distance between the starts of two tabs. */
  stride: number;
}

/** Where a dragged tab is drawn and the slot it would take when dropped. */
export interface DragPlace {
  start: number;
  slot: number;
}

/** Keeps a dragged tab within the row and finds the slot it covers most. */
export function placeDragged(start: number, { count, stride }: Slots): DragPlace {
  const last = (count - 1) * stride;
  const within = Math.max(0, Math.min(last, start));
  return { start: within, slot: Math.round(within / stride) };
}

/** By how many slots a tab makes room while another one moves from slot `from` to slot `to`. */
export function makeRoom(index: number, from: number, to: number): -1 | 0 | 1 {
  if (index > from && index <= to) return -1;
  if (index < from && index >= to) return 1;
  return 0;
}

/** Speed of scrolling from -1 to 1. It grows within `edge` of an end of the list, and beyond it. */
export function scrollSpeed(pointer: number, length: number, edge: number): number {
  const before = edge - pointer;
  const after = pointer - (length - edge);
  if (before > 0) return -Math.min(1, before / edge);
  return after > 0 ? Math.min(1, after / edge) : 0;
}
