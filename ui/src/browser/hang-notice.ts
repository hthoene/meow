import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, PageAction, TabId } from '../protocol.ts';
import { activeTab } from './state.ts';

/** Says that the visible page does not respond, and lets the user wait or end it. */
export class HangNotice {
  readonly #element = byId('hang', HTMLElement);
  #tab: TabId | null = null;

  constructor(send: SendCommand) {
    const offer = (id: string, action: PageAction): void => {
      byId(id, HTMLButtonElement).addEventListener('click', () => {
        if (this.#tab !== null) send({ type: 'controlPage', id: this.#tab, action });
      });
    };
    offer('wait-for-page', { type: 'wait' });
    offer('end-page', { type: 'end' });
  }

  render(state: BrowserState): void {
    const tab = activeTab(state);
    this.#tab = tab?.id ?? null;
    this.#element.hidden = !tab?.unresponsive;
  }
}
