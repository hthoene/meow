import { byId, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import { formatPercent } from '../percent.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { onMenuClick } from './anchor.ts';
import { activeTab } from './state.ts';

/** Tells in the address bar that the page has another size than usual, and opens a card to change it. */
export class ZoomSign {
  readonly #button = byId('zoom', HTMLButtonElement);
  readonly #label = byId('zoom-label', HTMLElement);
  #isOpen = false;

  constructor(send: SendCommand) {
    onMenuClick(this.#button, (anchor) => {
      send({ type: 'openMenu', menu: 'zoom', anchor });
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    if (event.type === 'menuShown') this.#isOpen = event.menu?.type === 'zoom';
    const zoom = activeTab(state)?.zoom;
    // The card would otherwise lose its place at the usual size.
    const isShown = zoom !== undefined && (zoom.changed || this.#isOpen);
    this.#button.hidden = !isShown;
    this.#button.toggleAttribute('data-open', this.#isOpen);
    if (!isShown) return;
    const percent = formatPercent(zoom.percent);
    setText(this.#label, percent);
    setLabel(this.#button, texts().zoomSign(percent));
  }
}
