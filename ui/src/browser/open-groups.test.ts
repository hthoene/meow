import assert from 'node:assert/strict';
import { test } from 'node:test';

import { groupsThatFit, type Lengths } from './open-groups.ts';
import { arrange } from './tab-order.ts';
import { createTab } from './test-tab.ts';

const LENGTHS: Lengths = {
  available: 0,
  tab: 200,
  pinned: 40,
  signedPinned: 60,
  head: 40,
  folded: 60,
  sign: 20,
  groupGap: 0,
};

/** One single tab and three groups of two, of which `a` was used last. All of them need 1520. */
const TABS = [
  createTab(1),
  ...['c', 'a', 'b'].flatMap((group, index) =>
    [2, 3].map((id) => ({
      ...createTab(10 * index + id, group),
      lastUsed: { a: 30, b: 20, c: 10 }[group] ?? 0,
    })),
  ),
];

function open(available: number, before = '', active: string | null = null, isSteady = false) {
  const situation = { active, open: new Set(before), isSteady };
  return [...groupsThatFit(arrange(TABS), { ...LENGTHS, available }, situation)].join('');
}

test('groups fold only when tabs would shrink, the one used longest ago first', () => {
  assert.equal(open(1520), 'abc');
  assert.equal(open(1519, 'abc'), 'ab');
  assert.equal(open(1139, 'ab'), 'a');
  assert.equal(open(759, 'a'), '');
});

test('the group of the visible tab is always open', () => {
  assert.equal(open(1519, 'abc', 'c'), 'ca');
  assert.equal(open(100, 'abc', 'c'), 'c');
});

test('groups do not fold and open again at the limit unless tabs open or close', () => {
  assert.equal(open(1520, 'ab', null, true), 'ab');
  assert.equal(open(1520, 'abc', null, true), 'abc');
  assert.equal(open(1540, 'ab', null, true), 'abc');
  assert.equal(open(1520, 'ab'), 'abc');
});

test('a group too long for the bar leaves its room to shorter ones', () => {
  const long = Array.from({ length: 9 }, (_, index) => ({
    ...createTab(100 + index, 'long'),
    lastUsed: 99,
  }));
  const situation = { active: null, open: new Set<string>(), isSteady: false };
  const lengths = { ...LENGTHS, available: 1600 };
  assert.deepEqual(
    [...groupsThatFit(arrange([...TABS, ...long]), lengths, situation)],
    ['a', 'b', 'c'],
  );
});
