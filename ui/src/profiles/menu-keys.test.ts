import assert from 'node:assert/strict';
import { test } from 'node:test';

import { entryAfter } from './menu-keys.ts';

const NAMES = ['Work', 'Home', 'Writing', 'New profile'];

test('arrow keys go around the menu', () => {
  assert.equal(entryAfter('ArrowDown', 3, NAMES), 0);
  assert.equal(entryAfter('ArrowUp', 0, NAMES), 3);
  assert.equal(entryAfter('End', 0, NAMES), 3);
});

test('a letter finds the next name that starts with it', () => {
  assert.equal(entryAfter('w', 0, NAMES), 2);
  assert.equal(entryAfter('W', 2, NAMES), 0);
  assert.equal(entryAfter('x', 2, NAMES), null);
  assert.equal(entryAfter('Enter', 2, NAMES), null);
});
