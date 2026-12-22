import type { BrowserState, Tab, TabId, TabPlace, UiEvent } from '../protocol.ts';

/** Returns the state after an event. */
export function applyEvent(state: BrowserState, event: UiEvent): BrowserState {
  switch (event.type) {
    case 'snapshot':
      return event.state;
    case 'tabOpened':
      return { ...state, tabs: state.tabs.toSpliced(event.index, 0, event.tab) };
    case 'tabUpdated':
      return {
        ...state,
        tabs: state.tabs.map((tab) => (tab.id === event.tab.id ? event.tab : tab)),
      };
    case 'tabClosed':
      return { ...state, tabs: state.tabs.filter((tab) => tab.id !== event.id) };
    case 'tabMoved':
      return { ...state, tabs: move(state.tabs, event.id, event.index) };
    case 'tabActivated':
      return { ...state, activeTab: event.id };
    case 'tabsArranged':
      return { ...state, tabs: rearrange(state.tabs, event.tabs) };
    case 'tabSettingsChanged':
      return { ...state, tabSettings: event.settings };
    case 'windowChanged':
      return { ...state, window: event.window };
    case 'extensionsChanged':
      return { ...state, extensions: event.extensions };
    case 'externalExtensionsChanged':
      return { ...state, externalExtensions: event.extensions };
    case 'extensionSettingsChanged':
      return { ...state, extensionSettings: event.settings };
    case 'appearanceChanged':
      return { ...state, appearance: event.appearance };
    case 'moduleButtonsChanged':
      return { ...state, moduleButtons: event.buttons };
    case 'modulesChanged':
      return { ...state, modules: event.modules };
    case 'privacyChanged':
      return { ...state, privacy: event.privacy };
    case 'profilesChanged':
      return { ...state, profiles: event.profiles };
    case 'downloadsChanged':
      return { ...state, downloads: event.downloads };
    case 'downloadSettingsChanged':
      return { ...state, downloadSettings: event.settings, downloadFolder: event.folder };
    case 'updatesChanged':
      return { ...state, updates: event.updates };
    // These change nothing, or are for other pages.
    case 'addOnsChanged':
    case 'addOnInstallationChanged':
    case 'modulePanelRequested':
    case 'tabMenu':
    case 'tabsTidied':
    case 'profileMenuRequested':
    case 'downloadMenuRequested':
    case 'profileChoice':
    case 'passwordAnswered':
    case 'warning':
    case 'warningIgnored':
    case 'focusAddressBar':
      return state;
  }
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
