import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { ADDRESS_WIDTH } from '../layout-widths.ts';
import type { BrowserState, Layout, TabPlacement } from '../protocol.ts';

/** Arranges the bar as configured and tells the browser how much space it takes. */
export class BarLayout {
  readonly #bar = byId('bar', HTMLElement);
  readonly #tabRow = byId('tab-row', HTMLElement);
  readonly #toolRow = byId('tool-row', HTMLElement);
  readonly #questions = byId('extension-questions', HTMLElement);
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
    const observer = new ResizeObserver(() => {
      this.#report();
    });
    const parts = [this.#bar, this.#tabRow, this.#toolRow, this.#questions];
    for (const part of parts) observer.observe(part);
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

  #report(): void {
    const side = this.#placement !== 'top';
    const heightOf = (part: HTMLElement) => part.getBoundingClientRect().height;
    const height = side ? heightOf(this.#toolRow) + heightOf(this.#questions) : heightOf(this.#bar);
    const width = side ? this.#tabRow.getBoundingClientRect().width : 0;
    const left = this.#placement === 'left' ? width : 0;
    const right = this.#placement === 'right' ? width : 0;
    const size = [height, left, right].join();
    if (size === this.#reported) return;
    this.#reported = size;
    this.#send({ type: 'resized', height, left, right });
  }
}
