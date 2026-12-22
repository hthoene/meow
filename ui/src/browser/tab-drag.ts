import { makeRoom, placeDragged, scrollSpeed } from './tab-slots.ts';

/** How far the pointer has to move before a press becomes a drag. */
const THRESHOLD = 5;
/** Size of the zone at both ends of the list in which dragging scrolls it. */
const SCROLL_EDGE = 40;
const SCROLL_PIXELS_PER_SECOND = 900;

interface Drag {
  readonly tab: HTMLElement;
  /** Where the pointer was pressed. */
  readonly origin: number;
  /** Distance from the start of the tab to the pointer. */
  readonly grip: number;
  pointer: number;
  /** A dropped tab stays where it is until the core reports the new order. */
  phase: 'pressed' | 'moving' | 'dropped';
}

export interface DragEvents {
  /** The tab starts to follow the pointer. */
  started: () => void;
  /** The tab was put in front of `before`, or at the end. */
  dropped: (tab: HTMLElement, before: Element | null) => void;
  /** The tab is no longer dragged, whether it moved or not. */
  ended: () => void;
}

/** Only tabs of the same zone change places: pinned ones, entries of several tabs, and all others. */
export function zoneOf(tab: Element): string {
  if (tab.hasAttribute('data-pinned')) return 'pinned';
  return tab.hasAttribute('data-gathered') ? 'gathered' : '';
}

/**
 * Lets the pointer drag tabs along their list. The document keeps the order of the core all the
 * time, tabs are only drawn elsewhere. That way tabs can open and close during a drag.
 */
export class TabDrag {
  readonly #list: HTMLElement;
  readonly #events: DragEvents;
  #drag: Drag | null = null;
  #vertical = false;
  #scrolling = false;

  constructor(list: HTMLElement, events: DragEvents) {
    this.#list = list;
    this.#events = events;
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
      this.#cancel();
    });
    list.addEventListener('scroll', () => {
      if (this.#drag?.phase === 'moving') this.#draw(this.#drag);
    });
    document.addEventListener(
      'keydown',
      (event) => {
        if (event.key !== 'Escape' || this.#drag?.phase !== 'moving') return;
        event.preventDefault();
        event.stopPropagation();
        this.#cancel();
      },
      { capture: true },
    );
  }

  /** Whether a tab is drawn away from its place in the document. */
  get active(): boolean {
    return this.#drag !== null && this.#drag.phase !== 'pressed';
  }

  setVertical(vertical: boolean): void {
    if (vertical === this.#vertical) return;
    this.#cancel();
    this.#vertical = vertical;
  }

  /** Changes the list and lets every tab glide from where it was seen to its new place. */
  glide(change: () => void): void {
    const tabs = this.#tabs();
    const before = new Map(tabs.map((tab) => [tab, this.#startOf(tab)]));
    for (const tab of tabs) tab.style.transition = 'none';
    change();
    const shifts = this.#tabs().map((tab) => {
      const start = before.get(tab);
      return { tab, end: tab.style.translate, shift: start && start - this.#startOf(tab) };
    });
    const moved = shifts.filter(({ shift }) => shift && Math.abs(shift) >= 1);
    for (const { tab, end, shift } of moved) {
      const [x = '', y = ''] = end.split(' ');
      const offset = (Number.parseFloat(this.#vertical ? y : x) || 0) + (shift ?? 0);
      tab.style.translate = this.#translation(offset);
    }
    // The transition needs a drawn start.
    this.#list.getBoundingClientRect();
    for (const tab of tabs) tab.style.removeProperty('transition');
    for (const { tab, end } of moved) {
      if (tab !== this.#drag?.tab) tab.style.translate = end;
    }
    this.redraw();
  }

  /** Follows a list that changed. A tab that is gone is no longer dragged. */
  redraw(): void {
    if (!this.#drag) return;
    if (!this.#drag.tab.isConnected) this.finish();
    else if (this.active) this.#draw(this.#drag);
  }

  /** Draws every tab at its place in the document again. */
  finish(): void {
    const drag = this.#drag;
    if (!drag) return;
    this.#drag = null;
    this.#list.removeAttribute('data-dragging');
    drag.tab.removeAttribute('data-dragged');
    for (const tab of this.#tabs()) tab.style.removeProperty('translate');
    if (drag.phase !== 'pressed') this.#events.ended();
  }

  /** Whether this tab was dropped and waits for its new place. */
  isDropped(tab: HTMLElement | undefined): boolean {
    return this.#drag?.phase === 'dropped' && this.#drag.tab === tab;
  }

  #press(event: PointerEvent): void {
    if (event.button !== 0 || event.pointerType === 'touch') return;
    const { target } = event;
    if (!(target instanceof Element) || !target.closest('[role="tab"]')) return;
    const tab = target.closest<HTMLElement>('.meow-tab');
    // The core decides about the place of entries.
    if (!tab || zoneOf(tab) === 'gathered') return;
    this.finish();
    const pointer = this.#vertical ? event.clientY : event.clientX;
    const grip = pointer - this.#startOf(tab);
    this.#drag = { tab, origin: pointer, grip, pointer, phase: 'pressed' };
    this.#list.setPointerCapture(event.pointerId);
  }

  #move(event: PointerEvent): void {
    const drag = this.#drag;
    if (!drag || drag.phase === 'dropped') return;
    if ((event.buttons & 1) === 0) {
      // The button was released outside of the window while the system had taken the pointer away.
      this.#release();
      return;
    }
    drag.pointer = this.#vertical ? event.clientY : event.clientX;
    if (drag.phase === 'pressed') {
      if (Math.abs(drag.pointer - drag.origin) < THRESHOLD) return;
      drag.phase = 'moving';
      this.#list.setPointerCapture(event.pointerId);
      this.#list.toggleAttribute('data-dragging', true);
      drag.tab.toggleAttribute('data-dragged', true);
      this.#events.started();
    }
    this.#draw(drag);
    this.#scroll();
  }

  #release(): void {
    const drag = this.#drag;
    if (drag?.phase !== 'moving') {
      if (drag?.phase === 'pressed') this.#drag = null;
      return;
    }
    const tabs = this.#zoneOf(drag.tab);
    const from = tabs.indexOf(drag.tab);
    const slot = this.#draw(drag);
    if (slot === from) {
      this.#cancel();
      return;
    }
    drag.phase = 'dropped';
    this.#events.dropped(drag.tab, tabs[slot > from ? slot + 1 : slot] ?? null);
  }

  #cancel(): void {
    if (this.#drag?.phase === 'pressed') this.#drag = null;
    if (!this.#drag) return;
    this.glide(() => {
      this.finish();
    });
  }

  /** Draws the tab at the pointer and the others around it. Returns the slot it would take. */
  #draw({ tab, pointer, grip }: Drag): number {
    const tabs = this.#zoneOf(tab);
    const from = tabs.indexOf(tab);
    const stride = this.#stride(tab);
    const start = pointer - this.#listStart() + this.#scrollOffset() - grip - this.#zoneStart(tabs);
    const place = placeDragged(start, { count: tabs.length, stride });
    tabs.forEach((other, index) => {
      const shift = makeRoom(index, from, place.slot) * stride;
      const offset = other === tab ? place.start - from * stride : shift;
      other.style.translate = offset === 0 ? '' : this.#translation(offset);
    });
    return place.slot;
  }

  /** Scrolls the list with every frame while the pointer is near one of its ends. */
  #scroll(): void {
    if (this.#scrolling || this.#scrollSpeed() === 0) return;
    this.#scrolling = true;
    let last = performance.now();
    const step = (time: number): void => {
      const speed = this.#scrollSpeed();
      this.#scrolling = speed !== 0;
      if (!this.#scrolling) return;
      const seconds = Math.max(0, time - last) / 1000;
      last = time;
      const distance = speed * SCROLL_PIXELS_PER_SECOND * seconds;
      // The list only stops at whole pixels, a slow start must not get lost.
      const pixels = Math.sign(distance) * Math.ceil(Math.abs(distance));
      if (this.#vertical) this.#list.scrollTop += pixels;
      else this.#list.scrollLeft += pixels;
      requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  #scrollSpeed(): number {
    if (this.#drag?.phase !== 'moving') return 0;
    const { clientWidth, clientHeight, scrollWidth, scrollHeight } = this.#list;
    const length = this.#vertical ? clientHeight : clientWidth;
    if ((this.#vertical ? scrollHeight : scrollWidth) <= length) return 0;
    return scrollSpeed(this.#drag.pointer - this.#listStart(), length, SCROLL_EDGE);
  }

  #tabs(): HTMLElement[] {
    return [...this.#list.children].filter((child) => child instanceof HTMLElement);
  }

  /** The tabs that this one can change places with. */
  #zoneOf(tab: HTMLElement): HTMLElement[] {
    const zone = zoneOf(tab);
    return this.#tabs().filter((other) => zoneOf(other) === zone);
  }

  /** Distance from the start of the list to its first tab of a zone. */
  #zoneStart([first]: HTMLElement[]): number {
    if (!first || first === this.#list.firstElementChild) return 0;
    return this.#vertical
      ? first.offsetTop - this.#list.offsetTop
      : first.offsetLeft - this.#list.offsetLeft;
  }

  #stride(tab: HTMLElement): number {
    const { width, height } = tab.getBoundingClientRect();
    const { rowGap } = getComputedStyle(this.#list);
    return this.#vertical ? height + (Number.parseFloat(rowGap) || 0) : width;
  }

  #startOf(tab: HTMLElement): number {
    const { left, top } = tab.getBoundingClientRect();
    return this.#vertical ? top : left;
  }

  #listStart(): number {
    return this.#startOf(this.#list);
  }

  #scrollOffset(): number {
    return this.#vertical ? this.#list.scrollTop : this.#list.scrollLeft;
  }

  #translation(offset: number): string {
    return this.#vertical ? `0px ${String(offset)}px` : `${String(offset)}px`;
  }
}
