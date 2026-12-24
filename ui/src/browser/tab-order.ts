import type { GroupName, Tab, TabId } from '../protocol.ts';

/** Several tabs of a website, which stand next to each other. */
export interface Group {
  readonly name: GroupName;
  readonly icon: string | null;
  readonly members: readonly Tab[];
  /** Those that the bar shows, if the group is open. */
  readonly tabs: Tab[];
}

/** What the bar shows one after the other. */
export type Item = Tab | Group;

/** Joins the tabs of each group, which already stand next to each other. All groups are folded. */
export function arrange(tabs: readonly Tab[]): Item[] {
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
      items.push({ name: group, icon, members, tabs: [] });
    }
    start = end;
  }
  return items;
}

/** A tab that is dragged out of the bar. */
export interface Leaver {
  readonly id: TabId;
  /** The tab that stays behind as the only one of its group. */
  readonly alone: TabId | null;
}

export function leaverOf(tabs: readonly Tab[], id: TabId): Leaver {
  const group = tabs.find((tab) => tab.id === id)?.group ?? null;
  const others = tabs.filter((tab) => group !== null && tab.group === group && tab.id !== id);
  return { id, alone: others.length === 1 ? (others[0]?.id ?? null) : null };
}

/** The tabs as they will be without the one that leaves. A single tab is no group. */
export function without(tabs: readonly Tab[], { id, alone }: Leaver): Tab[] {
  return tabs
    .filter((tab) => tab.id !== id)
    .map((tab) => (tab.id === alone ? { ...tab, group: null } : tab));
}

/** Shows the tabs of these groups. */
export function unfold(items: readonly Item[], open: ReadonlySet<GroupName>): Item[] {
  return items.map((item) =>
    isGroup(item) && open.has(item.name) ? { ...item, tabs: [...item.members] } : item,
  );
}

export function isGroup(item: Item): item is Group {
  return 'members' in item;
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
