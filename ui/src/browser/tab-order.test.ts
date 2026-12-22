import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Tab } from '../protocol.ts';
import { arrange, isEntry } from './tab-order.ts';

function tab(id: number, change: Partial<Tab> = {}): Tab {
  const page = { title: '', url: '', icon: null, loading: false, asleep: false };
  return {
    id,
    ...page,
    canGoBack: false,
    canGoForward: false,
    pinned: false,
    gathered: null,
    ...change,
  };
}

test('gathered tabs share one place behind the pinned ones', () => {
  const items = arrange([
    tab(1, { pinned: true }),
    tab(2),
    tab(3, { gathered: 'a.example' }),
    tab(4, { gathered: 'b.example', icon: 'data:b' }),
    tab(5, { gathered: 'a.example', icon: 'data:a' }),
    tab(6),
  ]);
  assert.deepEqual(
    items.map((item) => (isEntry(item) ? item : item.id)),
    [
      1,
      { name: 'a.example', icon: 'data:a', count: 2 },
      { name: 'b.example', icon: 'data:b', count: 1 },
      2,
      6,
    ],
  );
});
