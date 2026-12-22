import type { BrowserState, Tab, UiEvent } from '../protocol.ts';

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
    case 'tabsGathered': {
      const ids = new Set(event.ids);
      const change = { gathered: event.name };
      const tabs = state.tabs.map((tab) => (ids.has(tab.id) ? { ...tab, ...change } : tab));
      return { ...state, tabs };
    }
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
    case 'updatesChanged':
      return { ...state, updates: event.updates };
    // These change nothing, or are for other pages.
    case 'modulePanelRequested':
    case 'tabMenu':
    case 'tabsTidied':
    case 'profileMenuRequested':
    case 'profileChoice':
    case 'warning':
    case 'warningIgnored':
    case 'focusAddressBar':
      return state;
  }
}

/** The tab whose page is visible. */
export function activeTab(state: BrowserState): Tab | undefined {
  return state.tabs.find((tab) => tab.id === state.activeTab);
}
