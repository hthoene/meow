import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState } from '../protocol.ts';
import { waitingVersion } from '../update-status.ts';
import { onMenuClick } from './anchor.ts';

/** A quiet button in the toolbar while a new version waits for the user. It opens a small card. */
export class UpdateButton {
  readonly #button = byId('update', HTMLButtonElement);

  constructor(send: SendCommand) {
    onMenuClick(this.#button, (anchor) => {
      send({ type: 'openMenu', menu: 'update', anchor });
    });
  }

  render({ profiles, updates }: BrowserState): void {
    const isPrivate = profiles.current === null;
    this.#button.hidden = isPrivate || waitingVersion(updates) === null;
  }
}
