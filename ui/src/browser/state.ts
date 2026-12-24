import type { BrowserState, Tab, TabId, TabPlace, UiEvent } from '../protocol.ts';

/** Returns the state after an event. */
export function applyEvent(state: BrowserState, event: UiEvent): BrowserState {
  switch (event.type) {
    case 'snapshot':
      return event.state;
    case 'tabOpened':
    case 'tabUpdated':
    case 'tabClosed':
    case 'tabMoved':
    case 'tabsArranged':
      return { ...state, tabs: changeTabs(state.tabs, event) };
    case 'tabActivated':
      return activate(state, event.id, event.at);
    case 'tabSettingsChanged':
      return { ...state, tabSettings: event.settings };
    case 'windowChanged':
      return { ...state, window: event.window };
    case 'extensionsChanged':
      return { ...state, extensions: event.extensions };
    case 'externalExtensionsChanged':
      return { ...state, externalExtensions: event.extensions };
    case 'moduleButtonsChanged':
      return { ...state, moduleButtons: event.buttons };
    case 'modulesChanged':
      return { ...state, modules: event.modules };
    case 'profilesChanged':
      return { ...state, profiles: event.profiles };
    case 'downloadsChanged':
      return { ...state, downloads: event.downloads };
    case 'pageSavedChanged':
      return { ...state, pageSaved: event.saved };
    case 'bookmarkBarChanged':
      return { ...state, bookmarkBar: event.bar };
    case 'shortcutsChanged':
      return { ...state, shortcuts: event.groups };
    case 'extensionSettingsChanged':
    case 'appearanceChanged':
    case 'privacyChanged':
    case 'searchSettingsChanged':
    case 'downloadSettingsChanged':
    case 'updatesChanged':
      return changeSettings(state, event);
    default:
      // These change nothing here, or are for other pages.
      return state;
  }
}

type SettingsEvent = Extract<
  UiEvent,
  {
    type:
      | 'extensionSettingsChanged'
      | 'appearanceChanged'
      | 'privacyChanged'
      | 'searchSettingsChanged'
      | 'downloadSettingsChanged'
      | 'updatesChanged';
  }
>;

function changeSettings(state: BrowserState, event: SettingsEvent): BrowserState {
  switch (event.type) {
    case 'extensionSettingsChanged':
      return { ...state, extensionSettings: event.settings };
    case 'appearanceChanged':
      return { ...state, appearance: event.appearance };
    case 'privacyChanged':
      return { ...state, privacy: event.privacy };
    case 'searchSettingsChanged':
      return { ...state, search: event.settings };
    case 'downloadSettingsChanged':
      return { ...state, downloadSettings: event.settings, downloadFolder: event.folder };
    case 'updatesChanged':
      return { ...state, updates: event.updates };
  }
}

type TabEvent = Extract<
  UiEvent,
  { type: 'tabOpened' | 'tabUpdated' | 'tabClosed' | 'tabMoved' | 'tabsArranged' }
>;

function changeTabs(tabs: Tab[], event: TabEvent): Tab[] {
  switch (event.type) {
    case 'tabOpened':
      return tabs.toSpliced(event.index, 0, event.tab);
    case 'tabUpdated':
      return tabs.map((tab) => (tab.id === event.tab.id ? event.tab : tab));
    case 'tabClosed':
      return tabs.filter((tab) => tab.id !== event.id);
    case 'tabMoved':
      return move(tabs, event.id, event.index);
    case 'tabsArranged':
      return rearrange(tabs, event.tabs);
  }
}

/** Switching counts as use of both tabs. */
function activate(state: BrowserState, id: TabId, at: number): BrowserState {
  const used = [state.activeTab, id];
  const tabs = state.tabs.map((tab) => (used.includes(tab.id) ? { ...tab, lastUsed: at } : tab));
  return { ...state, tabs, activeTab: id };
}

function move(tabs: Tab[], id: TabId, index: number): Tab[] {
  const others = tabs.filter((tab) => tab.id !== id);
  const moved = tabs.filter((tab) => tab.id === id);
  return others.toSpliced(index, 0, ...moved);
}

function rearrange(tabs: Tab[], places: TabPlace[]): Tab[] {
  const known = new Map(tabs.map((tab) => [tab.id, tab]));
  return places.flatMap(({ id, group }) => {
    const tab = known.get(id);
    if (!tab) return [];
    return [tab.group === group ? tab : { ...tab, group }];
  });
}

/** The tab whose page is visible. */
export function activeTab(state: BrowserState): Tab | undefined {
  return state.tabs.find((tab) => tab.id === state.activeTab);
}
