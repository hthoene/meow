/** One of several neighbours that can change places. Sizes include the gap behind. */
export interface Slot {
  start: number;
  size: number;
}

/** Where a dragged tab is drawn and the slot it would take when dropped. */
export interface DragPlace {
  start: number;
  slot: number;
}

/** Keeps a dragged tab within the row. It passes a neighbour as soon as it covers half of it. */
export function placeDragged(start: number, slots: readonly Slot[], from: number): DragPlace {
  const size = slots[from]?.size ?? 0;
  const [first, last] = [slots[0], slots.at(-1)];
  const end = last ? last.start + last.size - size : 0;
  const within = Math.max(first?.start ?? 0, Math.min(end, start));
  const middle = (slot: Slot): number => slot.start + slot.size / 2;
  const passedAfter = slots.filter((slot, index) => index > from && within + size > middle(slot));
  const passedBefore = slots.filter((slot, index) => index < from && within < middle(slot));
  return { start: within, slot: from + passedAfter.length - passedBefore.length };
}

/** By how many times the size of the dragged tab another one makes room for its way between two slots. */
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
