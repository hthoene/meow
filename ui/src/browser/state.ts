import type { BrowserState, Tab, TabId, UiEvent } from '../protocol.ts';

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
    case 'tabMoved': {
      const others = state.tabs.filter((tab) => tab.id !== event.id);
      const moved = state.tabs.filter((tab) => tab.id === event.id);
      return { ...state, tabs: others.toSpliced(event.index, 0, ...moved) };
    }
    case 'tabActivated':
      return { ...state, activeTab: event.id };
    case 'tabsGathered':
      return { ...state, tabs: gather(state.tabs, event.ids, event.name) };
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
    case 'modulePanelRequested':
    case 'tabMenu':
    case 'tabsTidied':
    case 'profileMenuRequested':
    case 'downloadMenuRequested':
    case 'profileChoice':
    case 'warning':
    case 'warningIgnored':
    case 'focusAddressBar':
      return state;
  }
}

function gather(tabs: Tab[], ids: TabId[], gathered: Tab['gathered']): Tab[] {
  const chosen = new Set(ids);
  return tabs.map((tab) => (chosen.has(tab.id) ? { ...tab, gathered } : tab));
}

/** The tab whose page is visible. */
export function activeTab(state: BrowserState): Tab | undefined {
  return state.tabs.find((tab) => tab.id === state.activeTab);
}
