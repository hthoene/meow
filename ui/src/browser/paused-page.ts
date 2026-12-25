import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { AccountMenu, BrowserState, TabAccount, TabId, UiEvent } from '../protocol.ts';
import { activeTab } from './state.ts';

/** Takes the place of the visible page while its account waits because another one is open. */
export class PausedPage {
  readonly #element = byId('paused', HTMLElement);
  readonly #send: SendCommand;
  #shown: { tab: TabId; account: TabAccount } | null = null;
  #menu: AccountMenu | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    byId('paused-switch', HTMLButtonElement).addEventListener('click', () => {
      if (!this.#shown) return;
      const { tab, account } = this.#shown;
      send({ type: 'accounts', command: { type: 'use', tab, account: account.id } });
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    if (event.type === 'accounts') this.#menu = event.menu;
    const tab = activeTab(state);
    const isPaused = tab?.account?.paused === true && !tab.loading;
    this.#element.hidden = !isPaused;
    if (!isPaused || !tab.account) {
      this.#shown = null;
      return;
    }
    const isNew = this.#shown?.tab !== tab.id || this.#shown.account.id !== tab.account.id;
    this.#shown = { tab: tab.id, account: tab.account };
    this.#name(tab.account);
    // The answer names the account that is open instead.
    if (isNew) this.#send({ type: 'accounts', command: { type: 'describe' } });
  }

  #name({ id, name }: TabAccount): void {
    const all = texts();
    const menu = this.#menu?.tab === this.#shown?.tab ? this.#menu : null;
    const open = menu?.accounts.find((known) => known.id === menu.second && known.id !== id);
    setText(byId('paused-title', HTMLElement), all.accountPaused(name));
    setText(
      byId('paused-reason', HTMLElement),
      menu && open ? all.openInstead(open.name, menu.site) : all.anotherOpenInstead,
    );
    setText(byId('paused-switch', HTMLElement), all.switchToAccount(name));
  }
}
