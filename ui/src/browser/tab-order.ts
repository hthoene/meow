import type { Tab } from '../protocol.ts';

/** Several tabs of a website that share one place in the bar. */
export interface Entry {
  readonly name: string;
  readonly icon: string | null;
  readonly count: number;
}

/** What the bar shows, in this order: pinned tabs, entries, then all other tabs. */
export function arrange(tabs: readonly Tab[]): (Tab | Entry)[] {
  const pinned: Tab[] = [];
  const others: Tab[] = [];
  const entries = new Map<string, Entry>();
  for (const tab of tabs) {
    if (tab.gathered === null) {
      (tab.pinned ? pinned : others).push(tab);
      continue;
    }
    const { icon = null, count = 0 } = entries.get(tab.gathered) ?? {};
    entries.set(tab.gathered, { name: tab.gathered, icon: icon ?? tab.icon, count: count + 1 });
  }
  return [...pinned, ...entries.values(), ...others];
}

export function isEntry(item: Tab | Entry): item is Entry {
  return 'count' in item;
}
