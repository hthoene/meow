import { byId, setAttribute, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, TabAccount, UiEvent } from '../protocol.ts';
import { anchorOf, onMenuClick } from './anchor.ts';
import { activeTab } from './state.ts';

/** Says in words which account a tab uses, or nothing if its website has a single one. */
export function describeAccount(account: TabAccount | null): string {
  if (!account) return '';
  const { currentAccount, pausedAccount } = texts();
  return account.paused ? pausedAccount(account.name) : currentAccount(account.name);
}

/** Names the account of the visible tab at the end of the address, and opens the menu with all of them. */
export class AccountSign {
  readonly #button = byId('account', HTMLButtonElement);
  readonly #name = byId('account-name', HTMLElement);

  constructor(send: SendCommand) {
    const form = byId('address-form', HTMLFormElement);
    onMenuClick(this.#button, ({ pressedAt }) => {
      send({ type: 'openMenu', menu: 'accounts', anchor: anchorOf(form, pressedAt) });
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    if (event.type === 'menuShown')
      this.#button.toggleAttribute('data-open', event.menu?.type === 'accounts');
    const tab = activeTab(state);
    const account = tab?.account ?? null;
    this.#button.hidden = account === null;
    if (!tab || !account) return;
    setText(this.#name, account.name);
    setLabel(this.#button, describeAccount(account));
    this.#button.toggleAttribute('data-paused', account.paused);
    setAttribute(this.#button, 'aria-busy', String(account.paused && tab.loading));
  }
}
