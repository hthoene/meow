import { byId, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { onMenuClick } from './anchor.ts';
import { activeTab } from './state.ts';

/** Tells in the address bar that the page wanted to open windows, and opens a card with them. */
export class PopupSign {
  readonly #button = byId('popups', HTMLButtonElement);
  readonly #status = byId('popup-status', HTMLElement);

  constructor(send: SendCommand) {
    onMenuClick(this.#button, (anchor) => {
      send({ type: 'openMenu', menu: 'popups', anchor });
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    if (event.type === 'menuShown')
      this.#button.toggleAttribute('data-open', event.menu?.type === 'popups');
    const count = activeTab(state)?.blockedPopups.length ?? 0;
    const text = count > 0 ? texts().popupsBlocked(count) : '';
    this.#button.hidden = count === 0;
    setLabel(this.#button, text);
    setText(this.#status, text);
  }
}
