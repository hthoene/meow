import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { ADDRESS_WIDTH } from '../layout-widths.ts';
import type { BrowserState, Layout, TabPlacement } from '../protocol.ts';

/** How long the first frame may take, in milliseconds. Mostly it is there after a tenth of that. */
const FIRST_FRAME_LIMIT = 500;

/** Calls `report` for the first frame and whenever one of the parts gets another size. */
export function watchSizes(parts: HTMLElement[], report: () => void): void {
  const observer = new ResizeObserver(report);
  for (const part of parts) observer.observe(part);
  // The window only appears after the first report, and Windows may draw no frame before that.
  setTimeout(report, FIRST_FRAME_LIMIT);
}

/** Arranges the bar as configured and tells the browser how much space it takes. */
export class BarLayout {
  readonly #bar = byId('bar', HTMLElement);
  readonly #tabRow = byId('tab-row', HTMLElement);
  readonly #toolRow = byId('tool-row', HTMLElement);
  readonly #bookmarks = byId('bookmark-bar', HTMLElement);
  readonly #questions = byId('questions', HTMLElement);
  readonly #toolEnd = byId('tool-end', HTMLElement);
  readonly #controls = byId('window-controls', HTMLElement);
  readonly #send: SendCommand;
  #layout: Layout | null = null;
  #placement: TabPlacement = 'top';
  #reported = '';

  constructor(send: SendCommand) {
    this.#send = send;
  }

  render({ appearance: { layout } }: BrowserState): void {
    if (layout === this.#layout) return;
    this.#layout = layout;
    const root = document.documentElement;
    root.toggleAttribute('data-address-centered', layout.addressBar === 'centered');
    const addressWidth = layout.centeredAddressWidth ?? ADDRESS_WIDTH.default;
    this.#toolRow.style.setProperty('--centered-address-width', `${String(addressWidth)}px`);
    if (layout.tabs === this.#placement) return;
    this.#placement = layout.tabs;
    if (layout.tabs === 'top') delete root.dataset['sideTabs'];
    else root.dataset['sideTabs'] = layout.tabs;
    this.#moveParts(layout.tabs !== 'top');
    if (!this.#bar.hidden) this.#report();
  }

  /** Shows the bar once its content has arrived. */
  show(): void {
    if (!this.#bar.hidden) return;
    this.#bar.hidden = false;
    watchSizes([this.#bar, this.#tabRow, ...this.#rows()], () => {
      this.#report();
    });
  }

  /** Keeps the order of the document, and with it of the Tab key, equal to what is visible. */
  #moveParts(side: boolean): void {
    if (side) {
      this.#toolEnd.append(this.#controls);
      this.#bar.append(this.#tabRow);
    } else {
      this.#tabRow.append(this.#controls);
      this.#bar.prepend(this.#tabRow);
    }
  }

  /** What lies above the list if the tabs are at the side. */
  #rows(): HTMLElement[] {
    return [this.#toolRow, this.#bookmarks, this.#questions];
  }

  #report(): void {
    const side = this.#placement !== 'top';
    const list = this.#tabRow.getBoundingClientRect();
    const height = side ? list.top : this.#bar.getBoundingClientRect().height;
    const left = this.#placement === 'left' ? list.right : 0;
    const right = this.#placement === 'right' ? innerWidth - list.left : 0;
    const size = [height, left, right].join();
    if (size === this.#reported) return;
    this.#reported = size;
    const { style } = document.documentElement;
    style.setProperty('--page-inset', `${String(height)}px ${String(right)}px 0 ${String(left)}px`);
    this.#send({ type: 'resized', height, left, right });
  }
}
