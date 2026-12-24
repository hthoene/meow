import { byId, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { onMenuClick } from './anchor.ts';
import { activeTab } from './state.ts';

/** Tells in the address bar that the website can get a window of its own, and opens a card to install it. */
export class InstallSign {
  readonly #button = byId('install', HTMLButtonElement);

  constructor(send: SendCommand) {
    onMenuClick(this.#button, (anchor) => {
      send({ type: 'openMenu', menu: 'installApp', anchor });
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    if (event.type === 'menuShown')
      this.#button.toggleAttribute('data-open', event.menu?.type === 'installApp');
    this.#button.hidden = !activeTab(state)?.installable;
    setLabel(this.#button, texts().installAsApp);
  }
}
