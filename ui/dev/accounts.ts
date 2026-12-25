/**
 * Plays several accounts of the first website. `?accounts=1` only offers a second one, and with `?accounts=3` one
 * of them has to wait. `names=Personal,Work` changes what they are called, `incomplete` cannot keep every sign-in,
 * `paused` starts with an account that is not open, and `switchFails` never gets to another account.
 */
import type {
  Account,
  AccountCommand,
  AccountId,
  AccountMenu,
  BrowserState,
  Tab,
  TabAccount,
  TabId,
  UiCommand,
  UiEvent,
} from '../src/protocol.ts';

interface Actions {
  broadcast: (event: UiEvent) => void;
  update: (tab: Tab, change: Partial<Tab>) => void;
}

/** How long a switch takes, in milliseconds. */
const SWITCH_TIME = 1000;

export class Accounts {
  readonly #state: BrowserState;
  readonly #actions: Actions;
  readonly #site: string | null;
  readonly #isIncomplete: boolean;
  readonly #fails: boolean;
  #all: Account[];
  #second: AccountId | null;
  #switching: AccountId | null = null;

  constructor(state: BrowserState, options: URLSearchParams, actions: Actions) {
    this.#state = state;
    this.#actions = actions;
    this.#isIncomplete = options.has('incomplete');
    this.#fails = options.has('switchFails');
    const count = Number(options.get('accounts') ?? '0');
    const names = (options.get('names') ?? 'Personal,Work,Moderator').split(',');
    this.#site = count > 0 ? (state.tabs[0]?.website?.domain ?? null) : null;
    this.#all = names.slice(0, count).map((name, index) => ({ id: index + 1, name }));
    this.#second = this.#all[1]?.id ?? null;
    if (count < 2) return;
    this.#tabs().forEach((tab, index) => {
      const account = this.#all[index % count];
      if (account) tab.account = this.#describe(account);
    });
    const [first] = this.#tabs();
    const last = this.#all.at(-1);
    if (first && last && options.has('paused')) first.account = this.#describe(last);
    this.cover();
  }

  /** The browser takes the page away while its account is not open. */
  cover(): void {
    const tab = this.#state.tabs.find(({ id }) => id === this.#state.activeTab);
    document.documentElement.toggleAttribute('data-paused', tab?.account?.paused ?? false);
  }

  run(command: UiCommand): void {
    if (command.type === 'accounts') this.#answer(command.command);
  }

  /** A click on a tab whose account is not open changes to it. */
  resume(id: TabId): void {
    const account = this.#state.tabs.find((tab) => tab.id === id)?.account;
    if (account?.paused) this.#use(id, account.id);
  }

  #answer(command: AccountCommand): void {
    switch (command.type) {
      case 'describe':
        break;
      case 'use':
        this.#use(command.tab, command.account);
        break;
      case 'add':
        this.#add(command);
        break;
      case 'rename':
        this.#all = this.#all.map((known) =>
          known.id === command.account ? { ...known, name: command.name } : known,
        );
        this.#refresh();
        break;
      case 'remove':
        this.#remove(command.account);
        break;
    }
    this.#actions.broadcast({ type: 'accounts', menu: this.#menu() });
  }

  #menu(): AccountMenu | null {
    const tab = this.#state.tabs.find(({ id }) => id === this.#state.activeTab);
    if (!tab || this.#site === null || tab.website?.domain !== this.#site) return null;
    const further = this.#all.slice(1).map(({ id }) => id);
    return {
      tab: tab.id,
      site: this.#site,
      accounts: further.length > 0 ? this.#all : [],
      current: tab.account?.id ?? null,
      second: this.#second,
      switching: this.#switching,
      incomplete: this.#isIncomplete ? further : [],
    };
  }

  #add({ tab, name, first }: Extract<AccountCommand, { type: 'add' }>): void {
    const id = Math.max(...this.#all.map((known) => known.id)) + 1;
    this.#all = [...this.#all, { id, name }];
    const [original] = this.#all;
    if (original && first !== null) original.name = first;
    for (const known of this.#tabs()) {
      if (original) known.account ??= this.#describe(original);
    }
    this.#use(tab, id);
  }

  #remove(id: AccountId): void {
    this.#all = this.#all.filter((known) => known.id !== id);
    if (this.#second === id) this.#second = null;
    this.#refresh();
  }

  #use(id: TabId, account: AccountId): void {
    const tab = this.#state.tabs.find((known) => known.id === id);
    const next = this.#all.find((known) => known.id === account);
    if (!tab || !next || this.#switching !== null) return;
    const before = tab.account;
    if (!this.#describe(next).paused) {
      this.#actions.update(tab, { account: this.#describe(next) });
      return;
    }
    this.#switching = account;
    this.#actions.update(tab, { account: this.#describe(next), loading: true });
    setTimeout(() => {
      this.#switching = null;
      if (this.#fails) {
        this.#actions.update(tab, { account: before, loading: false });
        this.#actions.broadcast({ type: 'accountSwitchFailed', tab: id, account: next });
        return;
      }
      this.#second = account;
      this.#actions.update(tab, { loading: false });
      this.#refresh();
    }, SWITCH_TIME);
  }

  /** Tabs of a removed account go on with the first one, and a single account has no name. */
  #refresh(): void {
    const [first] = this.#all;
    for (const tab of this.#tabs()) {
      const account = this.#all.find(({ id }) => id === tab.account?.id) ?? first;
      const isNamed = account && this.#all.length > 1;
      this.#actions.update(tab, { account: isNamed ? this.#describe(account) : null });
    }
  }

  #describe({ id, name }: Account): TabAccount {
    return { id, name, paused: id !== this.#all[0]?.id && id !== this.#second };
  }

  #tabs(): Tab[] {
    return this.#state.tabs.filter(({ website }) => website?.domain === this.#site);
  }
}
