import { scrollSpeed } from '../browser/tab-slots.ts';
import type { BookmarkId } from '../protocol.ts';
import type { Drop, Place } from './drop.ts';

/** How far the pointer has to move before a press becomes a drag. */
const THRESHOLD = 5;
/** Size of the zone at both ends of the list in which dragging scrolls it. */
const SCROLL_EDGE = 32;
const SCROLL_PIXELS_PER_SECOND = 700;
/** How long the pointer rests on a closed folder before it opens, in milliseconds. */
const OPEN_DELAY = 600;

export interface DragSource {
  /** Where an entry goes that is dropped on another one, at a part of its size from 0 to 1. */
  dropOn: (dragged: BookmarkId, target: BookmarkId, part: number) => Drop | null;
  move: (dragged: BookmarkId, place: Place) => void;
  /** The pointer rests on the middle of an entry. */
  rest?: (target: BookmarkId) => void;
}

/**
 * Lets the pointer drag bookmarks within a list. Its items have a `data-id` and are or contain a
 * `.meow-bookmark`. The list stays as it is
 * and shows a line at the place where the bookmark would go.
 */
export class BookmarkDrag {
  readonly #list: HTMLElement;
  readonly #isVertical: boolean;
  readonly #source: DragSource;
  #dragged: BookmarkId | null = null;
  #isMoving = false;
  #isScrolling = false;
  #origin = { x: 0, y: 0 };
  #pointer = { x: 0, y: 0 };
  #drop: Drop | null = null;
  #rest: { target: BookmarkId; timer: ReturnType<typeof setTimeout> } | null = null;

  constructor(list: HTMLElement, isVertical: boolean, source: DragSource) {
    this.#list = list;
    this.#isVertical = isVertical;
    this.#source = source;
    list.addEventListener('pointerdown', (event) => {
      this.#press(event);
    });
    list.addEventListener('pointermove', (event) => {
      this.#move(event);
    });
    list.addEventListener('pointerup', () => {
      this.#release();
    });
    list.addEventListener('pointercancel', () => {
      this.#end();
    });
    list.addEventListener('scroll', () => {
      this.redraw();
    });
  }

  /** Marks the dragged entry and its new place in a list that changed. */
  redraw(): void {
    if (!this.#isMoving) return;
    const [target, part] = this.#targetAtPointer();
    const drop =
      target === null || this.#dragged === null
        ? null
        : this.#source.dropOn(this.#dragged, target, part);
    this.#drop = drop;
    for (const item of this.#items()) {
      const id = idOf(item);
      item.toggleAttribute('data-dragged', id === this.#dragged);
      const side = drop?.at === id ? drop.side : null;
      if (side === null) delete item.dataset['drop'];
      else item.dataset['drop'] = side;
    }
    this.#waitOn(drop?.side === 'into' ? drop.at : null);
  }

  #press({ button, pointerType, target, clientX, clientY }: PointerEvent): void {
    if (button !== 0 || pointerType === 'touch' || !(target instanceof Element)) return;
    const item = target.closest('.meow-bookmark')?.closest<HTMLElement>('[data-id]');
    this.#dragged = item ? idOf(item) : null;
    this.#origin = { x: clientX, y: clientY };
  }

  #move({ buttons, pointerId, clientX, clientY }: PointerEvent): void {
    if (this.#dragged === null) return;
    if ((buttons & 1) === 0) {
      this.#end();
      return;
    }
    this.#pointer = { x: clientX, y: clientY };
    if (!this.#isMoving) {
      const distance = Math.hypot(clientX - this.#origin.x, clientY - this.#origin.y);
      if (distance < THRESHOLD) return;
      this.#isMoving = true;
      // The click after it then belongs to the list instead of a bookmark.
      this.#list.setPointerCapture(pointerId);
      this.#list.toggleAttribute('data-dragging', true);
    }
    this.redraw();
    this.#scroll();
  }

  #release(): void {
    const [dragged, drop] = [this.#dragged, this.#drop];
    this.#end();
    if (dragged !== null && drop) this.#source.move(dragged, drop.place);
  }

  #end(): void {
    this.#dragged = null;
    if (!this.#isMoving) return;
    this.#isMoving = false;
    this.#drop = null;
    this.#waitOn(null);
    this.#list.removeAttribute('data-dragging');
    for (const item of this.#items()) {
      item.removeAttribute('data-dragged');
      delete item.dataset['drop'];
    }
  }

  #waitOn(target: BookmarkId | null): void {
    if (target === (this.#rest?.target ?? null)) return;
    clearTimeout(this.#rest?.timer);
    const { rest } = this.#source;
    this.#rest = null;
    if (target === null || !rest) return;
    const timer = setTimeout(() => {
      rest(target);
    }, OPEN_DELAY);
    this.#rest = { target, timer };
  }

  /** The item at the pointer, or the nearest one along the list. */
  #targetAtPointer(): [BookmarkId | null, number] {
    const pointer = this.#isVertical ? this.#pointer.y : this.#pointer.x;
    let nearest: [BookmarkId | null, number] = [null, 0];
    let distance = Infinity;
    for (const item of this.#items()) {
      const { left, top, width, height } = item.getBoundingClientRect();
      const [start, size] = this.#isVertical ? [top, height] : [left, width];
      const away = Math.max(start - pointer, pointer - start - size, 0);
      if (away >= distance || size === 0) continue;
      distance = away;
      nearest = [idOf(item), Math.min(Math.max((pointer - start) / size, 0), 1)];
    }
    return nearest;
  }

  /** Scrolls the list with every frame while the pointer is near one of its ends. */
  #scroll(): void {
    if (this.#isScrolling || !this.#isVertical || this.#speed() === 0) return;
    this.#isScrolling = true;
    let last = performance.now();
    const step = (time: number): void => {
      const speed = this.#speed();
      this.#isScrolling = speed !== 0;
      if (!this.#isScrolling) return;
      const pixels = (speed * SCROLL_PIXELS_PER_SECOND * Math.max(0, time - last)) / 1000;
      last = time;
      // The list only stops at whole pixels, a slow start must not get lost.
      this.#list.scrollTop += Math.sign(pixels) * Math.ceil(Math.abs(pixels));
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  #speed(): number {
    if (!this.#isMoving) return 0;
    const { top } = this.#list.getBoundingClientRect();
    return scrollSpeed(this.#pointer.y - top, this.#list.clientHeight, SCROLL_EDGE);
  }

  /** Items that lie outside of the visible part of a bar are no targets. */
  #items(): HTMLElement[] {
    return [...this.#list.querySelectorAll<HTMLElement>('[data-id]:not([inert])')];
  }
}

export function idOf({ dataset }: HTMLElement): BookmarkId {
  return Number(dataset['id']);
}
