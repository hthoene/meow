import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';

/** Says for some minutes that Meow closed unused tabs, and offers to bring them back. */
export class TidyNotice {
  readonly #element = byId('tidied', HTMLElement);
  readonly #text = byId('tidied-text', HTMLElement);
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(send: SendCommand) {
    byId('return-tidied', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'returnTidiedTabs' });
    });
  }

  render(_state: BrowserState, event: UiEvent): void {
    if (event.type !== 'tabsTidied') return;
    const { count, minutes } = event;
    clearTimeout(this.#timer);
    const isShown = count > 0 && minutes > 0;
    this.#element.hidden = !isShown;
    if (!isShown) return;
    setText(this.#text, texts().tabsTidied(count));
    this.#timer = setTimeout(() => {
      this.#element.hidden = true;
    }, minutes * 60_000);
  }
}
