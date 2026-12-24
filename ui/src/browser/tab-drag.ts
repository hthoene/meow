import type { Point } from '../protocol.ts';
import { makeRoom, placeDragged, scrollSpeed, type Slot } from './tab-slots.ts';

/** How far the pointer has to move before a press becomes a drag. */
const THRESHOLD = 5;
/** Size of the zone at both ends of the list in which dragging scrolls it. */
const SCROLL_EDGE = 40;
const SCROLL_PIXELS_PER_SECOND = 900;
/** How far the pointer has to leave the bar before the tab does. */
const LEAVE_DISTANCE = 32;

interface Size {
  readonly width: number;
  readonly height: number;
}

/** What a tab had in the bar before it left. */
interface Left extends Size {
  /** How far the list was scrolled. */
  readonly scrolled: number;
}

interface Drag {
  /** A tab, or a group with all its tabs. */
  readonly tab: HTMLElement;
  /** Where the pointer was pressed. */
  readonly origin: number;
  /** Distance from the start of the tab to the pointer. */
  readonly grip: number;
  pointer: number;
  /** A dropped tab stays where it is until the core reports the new order. */
  phase: 'pressed' | 'moving' | 'dropped';
  /** Set while it is outside of the bar, where the browser draws it. */
  left: Left | null;
}

export interface DragEvents {
  /** The tab starts to follow the pointer. */
  started: () => void;
  /** The tab was put in front of `before`, or at the end. */
  dropped: (tab: HTMLElement, before: Element | null) => void;
  /** Whether the tab can go to another window. */
  canLeave: (tab: HTMLElement) => boolean;
  /** The bar has to show itself without this tab, or with all tabs again. */
  left: (tab: HTMLElement | null) => void;
  /** The tab follows the pointer outside of the bar. */
  movedOutside: (tab: HTMLElement, pointer: Point, size: Size) => void;
  /** It does not any more. */
  cameBack: () => void;
  /** It ended there. */
  droppedOutside: () => void;
  /** The tab is no longer dragged, whether it moved or not. */
  ended: () => void;
}

/** What moves with a part of the bar: the tab itself, or the whole group if it is its head. */
export function movableOf(tab: Element): HTMLElement | null {
  return tab.matches('.meow-group-head')
    ? tab.closest<HTMLElement>('.meow-group')
    : tab.closest<HTMLElement>('.meow-tab');
}

/**
 * All that can change places with a tab or group, including itself. Tabs stay in their group, and pinned
 * ones among each other.
 */
export function neighboursOf(movable: Element): HTMLElement[] {
  const isPinned = movable.hasAttribute('data-pinned');
  return [...(movable.parentElement?.children ?? [])].filter(
    (child): child is HTMLElement =>
      child instanceof HTMLElement &&
      !child.matches('.meow-group-head') &&
      child.hasAttribute('data-pinned') === isPinned,
  );
}

/**
 * Lets the pointer drag tabs along their list. The document keeps the order of the core all the
 * time, tabs are only drawn elsewhere. That way tabs can open and close during a drag.
 */
export class TabDrag {
  readonly #list: HTMLElement;
  readonly #events: DragEvents;
  /** All that belongs to the tabs, also beside the list. */
  readonly #bar: HTMLElement;
  #drag: Drag | null = null;
  #vertical = false;
  #scrolling = false;

  constructor(bar: HTMLElement, list: HTMLElement, events: DragEvents) {
    this.#bar = bar;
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
    const before = new Map(tabs.map((tab) => [tab, this.#placeOf(tab)]));
    for (const tab of tabs) tab.style.transition = 'none';
    change();
    const shifts = this.#tabs().map((tab) => {
      const old = before.get(tab);
      const place = this.#placeOf(tab);
      // A tab that changed its group appears where it is now.
      const shift = old?.parent === place.parent ? old.start - place.start : 0;
      return { tab, end: tab.style.translate, shift };
    });
    const moved = shifts.filter(({ shift }) => Math.abs(shift) >= 1);
    for (const { tab, end, shift } of moved) {
      const [x = '', y = ''] = end.split(' ');
      const offset = (Number.parseFloat(this.#vertical ? y : x) || 0) + shift;
      tab.style.translate = this.#translation(offset);
    }
    // The transition needs a drawn start.
    this.#list.getBoundingClientRect();
    for (const tab of tabs) tab.style.removeProperty('transition');
    // A tab that is only pressed does not follow the pointer yet.
    const dragged = this.active ? this.#drag?.tab : null;
    for (const { tab, end } of moved) {
      if (tab !== dragged) tab.style.translate = end;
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
    this.#setAway(drag, false);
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
    const pressed = target.closest('.meow-tab');
    const tab = pressed && movableOf(pressed);
    if (!pressed || !tab) return;
    this.finish();
    const pointer = this.#vertical ? event.clientY : event.clientX;
    const grip = pointer - this.#startOf(tab);
    this.#drag = { tab, origin: pointer, grip, pointer, phase: 'pressed', left: null };
    // A click opens a group, and a captured pointer would take it away from the head.
    if (tab === pressed) this.#list.setPointerCapture(event.pointerId);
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
    this.#follow(drag, { x: event.clientX, y: event.clientY });
    this.#draw(drag);
    this.#scroll();
  }

  #release(): void {
    const drag = this.#drag;
    if (drag?.phase !== 'moving') {
      if (drag?.phase === 'pressed') this.#drag = null;
      return;
    }
    if (drag.left) {
      drag.phase = 'dropped';
      this.#events.droppedOutside();
      return;
    }
    const tabs = neighboursOf(drag.tab);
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

  /** The tab leaves the bar with the pointer and comes back with it. */
  #follow(drag: Drag, pointer: Point): void {
    const { left, right, top, bottom } = this.#bar.getBoundingClientRect();
    const distance = Math.max(
      left - pointer.x,
      pointer.x - right,
      top - pointer.y,
      pointer.y - bottom,
    );
    const isAway = drag.left !== null;
    if (isAway ? distance <= 0 : distance > LEAVE_DISTANCE && this.#events.canLeave(drag.tab)) {
      this.glide(() => {
        this.#setAway(drag, !isAway);
      });
    }
    if (drag.left) this.#events.movedOutside(drag.tab, pointer, drag.left);
  }

  #setAway(drag: Drag, away: boolean): void {
    const { left, tab } = drag;
    if ((left !== null) === away) return;
    const { offsetWidth: width, offsetHeight: height } = tab;
    drag.left = away ? { width, height, scrolled: this.#scrollOffset() } : null;
    tab.toggleAttribute('data-away', away);
    for (const other of this.#tabs()) other.style.removeProperty('translate');
    // A tab that is gone does not come back.
    if (tab.isConnected) this.#events.left(away ? tab : null);
    // The list was shorter without the tab.
    if (left)
      this.#list.scrollTo(this.#vertical ? { top: left.scrolled } : { left: left.scrolled });
    if (!away && drag.phase === 'moving') this.#events.cameBack();
  }

  /** Draws the tab at the pointer and the others around it. Returns the slot it would take. */
  #draw({ tab, pointer, grip, left }: Drag): number {
    const tabs = neighboursOf(tab);
    const from = tabs.indexOf(tab);
    if (left) return from;
    const slots = this.#slotsOf(tabs);
    const { start: own, size } = slots[from] ?? { start: 0, size: 0 };
    const parent = tab.parentElement ?? this.#list;
    // The group itself can still glide.
    const origin =
      parent === this.#list ? 0 : this.#vertical ? parent.offsetTop : parent.offsetLeft;
    const start = pointer - grip - this.#listStart() + this.#scrollOffset() - origin;
    const place = placeDragged(start, slots, from);
    tabs.forEach((other, index) => {
      const shift = other === tab ? place.start - own : makeRoom(index, from, place.slot) * size;
      other.style.translate = shift === 0 ? '' : this.#translation(shift);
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
    if (this.#drag?.phase !== 'moving' || this.#drag.left) return 0;
    const { clientWidth, clientHeight, scrollWidth, scrollHeight } = this.#list;
    const length = this.#vertical ? clientHeight : clientWidth;
    if ((this.#vertical ? scrollHeight : scrollWidth) <= length) return 0;
    return scrollSpeed(this.#drag.pointer - this.#listStart(), length, SCROLL_EDGE);
  }

  /** All that glides: what stands in the list, and the tabs of open groups within their group. */
  #tabs(): HTMLElement[] {
    return [...this.#list.querySelectorAll<HTMLElement>('.meow-group, .meow-tab')];
  }

  #placeOf(tab: HTMLElement): { parent: Element | null; start: number } {
    const parent = tab.parentElement;
    const origin = parent && parent !== this.#list ? this.#startOf(parent) : 0;
    return { parent, start: this.#startOf(tab) - origin };
  }

  /** The places in the document, whatever is drawn at the moment, from the start of the list or group. */
  #slotsOf(tabs: HTMLElement[]): Slot[] {
    const [first] = tabs;
    if (!first) return [];
    const { rowGap } = getComputedStyle(first.parentElement ?? first);
    const gap = this.#vertical ? Number.parseFloat(rowGap) || 0 : 0;
    return tabs.map((tab) => {
      if (this.#vertical) return { start: tab.offsetTop, size: tab.offsetHeight + gap };
      const margin = tab.matches('.meow-group') ? this.#marginOf(tab) : 0;
      return { start: tab.offsetLeft, size: tab.offsetWidth + margin };
    });
  }

  #marginOf(group: HTMLElement): number {
    return Number.parseFloat(getComputedStyle(group).marginInlineEnd) || 0;
  }

  #startOf(tab: Element): number {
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
