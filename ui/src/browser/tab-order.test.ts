import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Tab } from '../protocol.ts';
import { arrange, isGroup, near, shownTabs, type Item } from './tab-order.ts';

function tab(id: number, group: string | null = null, icon: string | null = null): Tab {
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
    question: null,
    website: null,
    connection: null,
    blockedPopups: [],
    zoom: { percent: 100, changed: false, canEnlarge: true, canShrink: true },
    media: { audible: false, muted: false, camera: false, microphone: false },
    unresponsive: false,
  };
}

const describe = (items: Item[]) =>
  items.map((item) =>
    isGroup(item)
      ? [item.name, item.icon, item.members.length, item.tabs.map(({ id }) => id)]
      : item.id,
  );

test('tabs of a group share one place and only an open group shows them', () => {
  const tabs = [
    tab(1),
    tab(2, 'a.example'),
    tab(3, 'a.example', 'data:a'),
    tab(4, 'b.example', 'data:b'),
    tab(5, 'b.example'),
    tab(6),
  ];
  assert.deepEqual(describe(arrange(tabs, new Set(['b.example']))), [
    1,
    ['a.example', 'data:a', 2, []],
    ['b.example', 'data:b', 2, [4, 5]],
    6,
  ]);
});

test('a long bar begins with what is close to the visible tab', () => {
  const single = Array.from({ length: 10 }, (_, index) => tab(index));
  const group = Array.from({ length: 10 }, (_, index) => tab(10 + index, 'a.example'));
  const items = arrange([...single, ...group], new Set(['a.example']));
  assert.deepEqual(describe(near(items, 15, 2)), [8, 9, ['a.example', null, 10, [13, 14, 15, 16]]]);
  assert.deepEqual(shownTabs(near(items, null, 2)).length, 2);
});
