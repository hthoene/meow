import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { onMenuClick } from './anchor.ts';

/** Opens the menu with everything that has no button of its own. */
export class MainMenuButton {
  readonly #button = byId('main-menu', HTMLButtonElement);

  constructor(send: SendCommand) {
    onMenuClick(this.#button, (anchor) => {
      send({ type: 'openMenu', menu: 'main', anchor });
    });
  }

  render(_state: BrowserState, event: UiEvent): void {
    if (event.type !== 'menuShown') return;
    this.#button.toggleAttribute('data-open', event.menu?.type === 'main');
  }
}
