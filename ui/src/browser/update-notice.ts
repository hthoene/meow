import { byId, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, Updates } from '../protocol.ts';
import { describeUpdate, UpdateAction } from '../update-status.ts';

/** A quiet button in the toolbar while a new version waits for the user. It opens the details. */
export class UpdateNotice {
  readonly #button = byId('update', HTMLButtonElement);
  readonly #notice = byId('update-notice', HTMLElement);
  readonly #text = byId('update-text', HTMLElement);
  readonly #action: UpdateAction;
  #shown = '';

  constructor(send: SendCommand) {
    this.#action = new UpdateAction(byId('update-action', HTMLButtonElement), send);
    this.#button.addEventListener('click', () => {
      this.#open(this.#notice.hidden !== false);
    });
  }

  render({ updates }: BrowserState): void {
    const shown = JSON.stringify([texts().languageName, updates]);
    if (shown === this.#shown) return;
    this.#shown = shown;
    const isWaiting = isForUser(updates);
    this.#button.hidden = !isWaiting;
    if (!isWaiting) {
      this.#open(false);
      return;
    }
    setLabel(this.#button, texts().updateNotice);
    setText(this.#text, describeUpdate(updates.status));
    this.#action.show(updates.status);
  }

  #open(isOpen: boolean): void {
    this.#notice.hidden = !isOpen;
    this.#button.ariaExpanded = String(isOpen);
  }
}

/** Downloads that Meow starts on its own are no news before they are ready. */
function isForUser({ status, settings }: Updates): boolean {
  if (status.type === 'ready') return true;
  return settings.mode === 'notify' && 'version' in status && status.version !== null;
}
