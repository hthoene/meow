import { byId, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import { formatPercent } from '../percent.ts';
import type { BrowserState, TabId } from '../protocol.ts';
import { activeTab } from './state.ts';

/** Tells in the address bar that the page has another size than usual, and returns to that. */
export class ZoomSign {
  readonly #button = byId('zoom', HTMLButtonElement);
  #tab: TabId | null = null;

  constructor(send: SendCommand) {
    this.#button.addEventListener('click', () => {
      if (this.#tab !== null) send({ type: 'zoom', id: this.#tab, step: 'reset' });
    });
  }

  render(state: BrowserState): void {
    const tab = activeTab(state);
    this.#tab = tab?.id ?? null;
    this.#button.hidden = !tab?.zoom.changed;
    if (!tab?.zoom.changed) return;
    const percent = formatPercent(tab.zoom.percent);
    setText(this.#button, percent);
    setLabel(this.#button, texts().resetZoom(percent));
  }
}
