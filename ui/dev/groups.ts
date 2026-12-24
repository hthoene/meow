import type {
  BrowserState,
  Tab,
  TabId,
  TransferCommand,
  UiCommand,
  UiEvent,
} from '../src/protocol.ts';

interface Actions {
  broadcast: (event: UiEvent) => void;
  activate: (id: TabId) => void;
}

/** Puts tabs of the same website together, as the core does. */
export class Groups {
  readonly #state: BrowserState;
  readonly #actions: Actions;
  #isBusy = false;
  #dragged: TabId | null = null;

  constructor(state: BrowserState, actions: Actions) {
    this.#state = state;
    this.#actions = actions;
    this.#group();
  }

  run(command: UiCommand): void {
    const { tabs } = this.#state;
    switch (command.type) {
      case 'activateGroup': {
        const members = tabs.filter(({ group }) => group === command.name);
        const tab = members.toSorted((a, b) => b.lastUsed - a.lastUsed)[0];
        if (tab) this.#actions.activate(tab.id);
        return;
      }
      case 'moveGroup': {
        const others = tabs.filter(({ group }) => group !== command.name);
        const moved = tabs.filter(({ group }) => group === command.name);
        const target = others.findIndex(({ id }) => id === command.before);
        this.#state.tabs = others.toSpliced(target < 0 ? others.length : target, 0, ...moved);
        this.#tell();
        return;
      }
      case 'transfer':
        this.#transfer(command.command);
        return;
      case 'setTabBarBusy':
        this.#isBusy = command.busy;
        this.arrange();
        return;
      case 'setTabSettings':
        this.#state.tabSettings = command.settings;
        this.#actions.broadcast({ type: 'tabSettingsChanged', settings: command.settings });
        this.arrange();
        return;
    }
  }

  /** There is no other window, so a tab that leaves the bar comes back. */
  #transfer(command: TransferCommand): void {
    if (command.type === 'drag') this.#dragged = command.id;
    if (command.type !== 'drop' || this.#dragged === null) return;
    const id = this.#dragged;
    const index = this.#state.tabs.findIndex((tab) => tab.id === id);
    this.#actions.broadcast({ type: 'tabMoved', id, index });
  }

  /** Switching to a tab counts as use of both. Returns the time. */
  activate(id: TabId): number {
    const at = Date.now();
    for (const tab of this.#state.tabs)
      if (tab.id === id || tab.id === this.#state.activeTab) tab.lastUsed = at;
    this.#state.activeTab = id;
    return at;
  }

  /** Where a tab goes that moves in front of another one, or to the end of its group or the bar. */
  placeOf({ group }: Tab, before: TabId | null): number | null {
    const { tabs } = this.#state;
    const target = tabs.findIndex(({ id }) => id === before);
    if (before !== null) return target < 0 ? null : target;
    const last = tabs.findLastIndex((open) => group !== null && open.group === group);
    return last < 0 ? tabs.length : last + 1;
  }

  /** Forms the groups again unless the pointer is in the tab bar. */
  arrange(): void {
    const places = this.#describe();
    if (this.#isBusy) return;
    this.#group();
    if (places !== this.#describe()) this.#tell();
  }

  #describe(): string {
    return JSON.stringify(this.#state.tabs.map(({ id, group }) => [id, group]));
  }

  #tell(): void {
    const tabs = this.#state.tabs.map(({ id, group }) => ({ id, group }));
    this.#actions.broadcast({ type: 'tabsArranged', tabs });
  }

  #group(): void {
    const { tabs, tabSettings } = this.#state;
    const websites = Map.groupBy(tabs, websiteOf);
    this.#state.tabs = tabs.flatMap((tab) => {
      const website = tabSettings.groupWebsites ? websiteOf(tab) : null;
      const members = website === null ? [] : (websites.get(website) ?? []);
      if (members.length < 2) return [Object.assign(tab, { group: null })];
      if (members[0] !== tab) return [];
      return members.map((member) => Object.assign(member, { group: website }));
    });
  }
}

function websiteOf({ url, pinned }: Tab): string | null {
  if (pinned || !url.startsWith('http')) return null;
  return new URL(url).host.replace(/^www\./, '');
}
