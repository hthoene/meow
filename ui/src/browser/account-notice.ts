import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { activeTab } from './state.ts';

/** How long the notice stays, in milliseconds. The menu offers the same later. */
const DURATION = 60_000;

type Failure = Extract<UiEvent, { type: 'accountSwitchFailed' }>;

/** Says that the visible tab could not change its account, and offers to try again. */
export class AccountNotice {
  readonly #element = byId('switch-failed', HTMLElement);
  readonly #text = byId('switch-failed-text', HTMLElement);
  #failure: Failure | null = null;
  /** The tab may still look as if it loads when the failure is known. */
  #hasEnded = false;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(send: SendCommand) {
    byId('switch-again', HTMLButtonElement).addEventListener('click', () => {
      if (!this.#failure) return;
      const { tab, account } = this.#failure;
      this.#forget();
      send({ type: 'accounts', command: { type: 'use', tab, account: account.id } });
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    if (event.type === 'accountSwitchFailed') this.#remember(event);
    const tab = activeTab(state);
    if (!tab || this.#failure?.tab !== tab.id) {
      this.#element.hidden = true;
      return;
    }
    if (!tab.loading) this.#hasEnded = true;
    // The user went on.
    else if (this.#hasEnded) {
      this.#forget();
      return;
    }
    this.#element.hidden = false;
    setText(this.#text, texts().accountSwitchFailed(this.#failure.account.name));
  }

  #remember(failure: Failure): void {
    this.#failure = failure;
    this.#hasEnded = false;
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => {
      this.#forget();
    }, DURATION);
  }

  #forget(): void {
    clearTimeout(this.#timer);
    this.#failure = null;
    this.#element.hidden = true;
  }
}
