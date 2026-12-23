import type { GroupName, Tab } from '../protocol.ts';
import { isGroup, type Group, type Item } from './tab-order.ts';
import { countSigned, countSigns } from './tab-signs.ts';

/** How much of the bar its parts take in the direction of the tabs, in pixels, with the gaps behind them. */
export interface Lengths {
  /** All that the tabs can have. */
  readonly available: number;
  /** A tab that did not have to shrink. */
  readonly tab: number;
  readonly pinned: number;
  readonly signedPinned: number;
  /** The head of an open group. */
  readonly head: number;
  readonly folded: number;
  /** What each sign adds to a folded group. */
  readonly sign: number;
  readonly groupGap: number;
}

interface Situation {
  /** The group of the visible tab, which is always open. */
  readonly active: GroupName | null;
  readonly open: ReadonlySet<GroupName>;
  /** Whether the number of tabs is the same as before. */
  readonly isSteady: boolean;
}

/**
 * The groups that can be open without making a tab narrower. Those used last come first.
 *
 * As long as no tab opens or closes, a folded group waits for room for one more sign. A sign that comes and
 * goes, or a window edge that trembles, would fold and open it all the time otherwise.
 */
export function groupsThatFit(
  items: readonly Item[],
  lengths: Lengths,
  { active, open, isSteady }: Situation,
): Set<GroupName> {
  const spare = isSteady ? lengths.sign : 0;
  const rank = (group: Group): number =>
    group.name === active ? Infinity : Math.max(...group.members.map(({ lastUsed }) => lastUsed));
  const groups = items.filter(isGroup).map((group) => ({ group, rank: rank(group) }));
  let free = lengths.available;
  for (const item of items)
    free -= isGroup(item) ? foldedLength(item, lengths) : lengthOf(item, lengths);
  const fitting = new Set<GroupName>();
  for (const { group } of groups.sort((a, b) => b.rank - a.rank)) {
    const { name, members } = group;
    const { head, tab, groupGap } = lengths;
    const more = head + members.length * tab + groupGap - foldedLength(group, lengths);
    if (name !== active && free - more < (open.has(name) ? 0 : spare)) continue;
    free -= more;
    fitting.add(name);
  }
  return fitting;
}

function lengthOf(tab: Tab, { tab: full, pinned, signedPinned }: Lengths): number {
  if (!tab.pinned) return full;
  return countSigned([tab]) > 0 ? signedPinned : pinned;
}

function foldedLength({ members }: Group, { folded, sign, groupGap }: Lengths): number {
  return folded + countSigns(members) * sign + groupGap;
}
