import { byId } from '../dom.ts';
import type { IncomingTab } from '../protocol.ts';

/** Shows where a tab from another window goes that the user drags over this one. */
export class DropMark {
  readonly #mark = byId('drop-mark', HTMLElement);
  readonly #list: HTMLElement;
  readonly #take: (before: Element | null) => void;

  /** `take` gets the tab or group behind the new one. */
  constructor(list: HTMLElement, take: (before: Element | null) => void) {
    this.#list = list;
    this.#take = take;
  }

  update(tab: IncomingTab | null, vertical: boolean): void {
    this.#mark.hidden = !tab || tab.dropped;
    if (!tab) return;
    const pointer = vertical ? tab.pointer.y : tab.pointer.x;
    const parts = [...this.#list.children];
    const candidates = parts.filter((part) => part.hasAttribute('data-pinned') === tab.pinned);
    const after = candidates.find((part) => {
      const { start, end } = extentOf(part, vertical);
      return pointer < (start + end) / 2;
    });
    const last = candidates.at(-1);
    // Pinned tabs come first, whether there are any so far or not.
    const end = last ? parts.indexOf(last) + 1 : tab.pinned ? 0 : parts.length;
    const index = after ? parts.indexOf(after) : end;
    if (tab.dropped) this.#take(parts[index] ?? null);
    else this.#place(parts[index - 1], parts[index], vertical);
  }

  #place(before: Element | undefined, after: Element | undefined, vertical: boolean): void {
    const list = this.#list.getBoundingClientRect();
    const bounds = extentOf(this.#list, vertical);
    const start = before ? extentOf(before, vertical).end : bounds.start;
    const end = after ? extentOf(after, vertical).start : start;
    // Half of the line stays inside the list, which can also be scrolled.
    const { offsetWidth, offsetHeight } = this.#mark;
    const thickness = Math.min(offsetWidth, offsetHeight);
    const middle = before && after ? (start + end) / 2 : before ? start : end;
    const place = Math.max(bounds.start, Math.min(bounds.end, middle)) - thickness / 2;
    this.#mark.toggleAttribute('data-vertical', vertical);
    this.#mark.style.left = `${String(vertical ? list.left : place)}px`;
    this.#mark.style.top = `${String(vertical ? place : list.top)}px`;
    this.#mark.style.setProperty(
      '--length',
      `${String(vertical ? this.#list.clientWidth : list.height)}px`,
    );
  }
}

function extentOf(part: Element, vertical: boolean): { start: number; end: number } {
  const { left, right, top, bottom } = part.getBoundingClientRect();
  return vertical ? { start: top, end: bottom } : { start: left, end: right };
}
