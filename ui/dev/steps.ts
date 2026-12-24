import type { BrowserState, UiEvent } from '../src/protocol.ts';

/** The menu of the back and forward buttons. */
export function describeSteps(state: BrowserState): UiEvent {
  const { appearance, activeTab } = state;
  const pages = state.tabs.map(({ title, url, icon }, position) => ({
    position,
    url,
    title,
    icon,
  }));
  const empty = { position: pages.length, url: '', title: '', icon: null };
  const unknown = {
    position: 9,
    url: 'https://ferry.example/timetable',
    title: 'Ferry',
    icon: null,
  };
  return {
    type: 'pageSteps',
    steps: { appearance, tab: activeTab ?? 0, pages: [...pages, unknown, empty] },
  };
}
