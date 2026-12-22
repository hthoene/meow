import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState } from '../protocol.ts';
import { waitingVersion } from '../update-status.ts';
import { onMenuClick } from './anchor.ts';

/** A quiet button in the toolbar while a new version waits for the user. It opens a small menu. */
export class UpdateButton {
  readonly #button = byId('update', HTMLButtonElement);

  constructor(send: SendCommand) {
    onMenuClick(this.#button, (anchor) => {
      send({ type: 'openMenu', menu: 'update', anchor });
    });
  }

  render({ updates }: BrowserState): void {
    this.#button.hidden = waitingVersion(updates) === null;
  }
}
