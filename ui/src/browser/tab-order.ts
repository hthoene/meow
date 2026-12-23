import type { GroupName, Tab, TabId } from '../protocol.ts';

/** Several tabs of a website, which stand next to each other. */
export interface Group {
  readonly name: GroupName;
  readonly icon: string | null;
  readonly count: number;
  /** Those that the bar shows, if the group is open. */
  readonly tabs: Tab[];
}

/** What the bar shows one after the other. */
export type Item = Tab | Group;

/** Joins the tabs of each group. They already stand next to each other. */
export function arrange(tabs: readonly Tab[], open: ReadonlySet<GroupName>): Item[] {
  const items: Item[] = [];
  let start = 0;
  while (start < tabs.length) {
    const first = tabs[start];
    if (!first) break;
    const { group } = first;
    let end = start + 1;
    while (group !== null && tabs[end]?.group === group) end += 1;
    if (group === null) {
      items.push(first);
    } else {
      const members = tabs.slice(start, end);
      const icon = members.find((tab) => tab.icon !== null)?.icon ?? null;
      const shown = open.has(group) ? members : [];
      items.push({ name: group, icon, count: members.length, tabs: shown });
    }
    start = end;
  }
  return items;
}

export function isGroup(item: Item): item is Group {
  return 'count' in item;
}

/** The tabs that have a place of their own in the bar. */
export function shownTabs(items: readonly Item[]): Tab[] {
  return items.flatMap((item) => (isGroup(item) ? item.tabs : [item]));
}

/** At most `count` tabs and groups on each side of the visible tab. */
export function near(items: readonly Item[], active: TabId | null, count: number): Item[] {
  const around = <T>(list: readonly T[], isActive: (entry: T) => boolean): T[] => {
    const index = Math.max(0, list.findIndex(isActive));
    return list.slice(Math.max(0, index - count), index + count);
  };
  const isActive = (tab: Tab): boolean => tab.id === active;
  const close = around(items, (item) => shownTabs([item]).some(isActive));
  return close.map((item) =>
    isGroup(item) ? { ...item, tabs: around(item.tabs, isActive) } : item,
  );
}
