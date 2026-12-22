import { byId, setAttribute } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import { SIDE_WIDTH } from '../layout-widths.ts';
import type { Appearance, BrowserState } from '../protocol.ts';

/** Largest part of the window the list may take, as in `side-tabs.css`. */
const WINDOW_SHARE = 0.4;

/** The inner edge of the tab list at the side. Moving it changes the width of the list. */
export class SideEdge {
  readonly #edge = byId('side-edge', HTMLElement);
  readonly #list = byId('tab-row', HTMLElement);
  readonly #send: SendCommand;
  #appearance: Appearance | null = null;
  #width: number = SIDE_WIDTH.default;
  #drag: { x: number; listWidth: number; savedWidth: number } | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#edge.addEventListener('pointerdown', (event) => {
      if (event.button !== 0) return;
      this.#edge.setPointerCapture(event.pointerId);
      this.#drag = { x: event.clientX, listWidth: this.#listWidth(), savedWidth: this.#width };
    });
    this.#edge.addEventListener('pointermove', (event) => {
      if (!this.#drag) return;
      this.#resize(this.#drag.listWidth + this.#outward(event.clientX - this.#drag.x));
    });
    this.#edge.addEventListener('lostpointercapture', () => {
      const changed = this.#drag && this.#drag.savedWidth !== this.#width;
      this.#drag = null;
      if (changed) this.#save(this.#width);
    });
    this.#edge.addEventListener('dblclick', () => {
      this.#reset();
    });
    this.#edge.addEventListener('keydown', (event) => {
      if (this.#runKey(event.key)) event.preventDefault();
    });
  }

  render({ appearance }: BrowserState): void {
    const previous = this.#appearance?.layout.sideTabsWidth;
    this.#appearance = appearance;
    const width = appearance.layout.sideTabsWidth;
    // Until the browser confirms a new width, its reports still contain the old one.
    if (width !== previous && !this.#drag) this.#show(width ?? SIDE_WIDTH.default);
    this.#describeWidth();
  }

  #runKey(key: string): boolean {
    if (key === 'Enter') {
      this.#reset();
      return true;
    }
    const width = this.#widthAfter(key);
    if (width === null) return false;
    this.#resize(width);
    this.#save(this.#width);
    return true;
  }

  #widthAfter(key: string): number | null {
    switch (key) {
      case 'ArrowLeft':
        return this.#listWidth() + this.#outward(-SIDE_WIDTH.step);
      case 'ArrowRight':
        return this.#listWidth() + this.#outward(SIDE_WIDTH.step);
      case 'Home':
        return SIDE_WIDTH.min;
      case 'End':
        return SIDE_WIDTH.max;
      default:
        return null;
    }
  }

  /** A movement to the right makes a list at the left wider and one at the right narrower. */
  #outward(distance: number): number {
    return this.#appearance?.layout.tabs === 'right' ? -distance : distance;
  }

  #listWidth(): number {
    return this.#list.getBoundingClientRect().width;
  }

  #resize(width: number): void {
    const max = Math.min(SIDE_WIDTH.max, window.innerWidth * WINDOW_SHARE);
    this.#show(Math.round(Math.min(max, Math.max(SIDE_WIDTH.min, width))));
  }

  #reset(): void {
    this.#show(SIDE_WIDTH.default);
    this.#save(null);
  }

  #show(width: number): void {
    this.#width = width;
    this.#list.style.setProperty('--side-width', `${String(width)}px`);
    this.#edge.setAttribute('aria-valuemin', String(SIDE_WIDTH.min));
    this.#edge.setAttribute('aria-valuemax', String(SIDE_WIDTH.max));
    this.#edge.setAttribute('aria-valuenow', String(width));
    this.#describeWidth();
  }

  #describeWidth(): void {
    setAttribute(this.#edge, 'aria-valuetext', texts().pixels(this.#width));
  }

  #save(sideTabsWidth: number | null): void {
    if (!this.#appearance) return;
    const layout = { ...this.#appearance.layout, sideTabsWidth };
    this.#send({ type: 'setAppearance', appearance: { ...this.#appearance, layout } });
  }
}
