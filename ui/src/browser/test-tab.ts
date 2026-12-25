import type { Tab } from '../protocol.ts';

/** A tab for tests. */
export function createTab(
  id: number,
  group: string | null = null,
  icon: string | null = null,
): Tab {
  return {
    id,
    title: '',
    url: '',
    icon,
    loading: false,
    asleep: false,
    canGoBack: false,
    canGoForward: false,
    pinned: false,
    group,
    lastUsed: 0,
    question: null,
    website: null,
    account: null,
    connection: null,
    blockedPopups: [],
    zoom: { percent: 100, changed: false, canEnlarge: true, canShrink: true },
    media: { audible: false, muted: false, camera: false, microphone: false },
    installable: false,
    unresponsive: false,
  };
}
