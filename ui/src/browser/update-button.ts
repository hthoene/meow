import { anchorOf, byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState } from '../protocol.ts';
import { waitingVersion } from '../update-status.ts';

/** A quiet button in the toolbar while a new version waits for the user. It opens a small menu. */
export class UpdateButton {
  readonly #button = byId('update', HTMLButtonElement);

  constructor(send: SendCommand) {
    this.#button.addEventListener('click', () => {
      send({ type: 'openMenu', menu: 'update', anchor: anchorOf(this.#button) });
    });
  }

  render({ updates }: BrowserState): void {
    this.#button.hidden = waitingVersion(updates) === null;
  }
}
