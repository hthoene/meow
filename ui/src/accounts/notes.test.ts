import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { AccountMenu } from '../protocol.ts';
import { notesOf, suggestName } from './notes.ts';

const [personal, work, moderator] = [
  { id: 1, name: 'Personal' },
  { id: 2, name: 'Work' },
  { id: 5, name: 'Moderator' },
];
const menu: AccountMenu = {
  tab: 1,
  site: 'chat.example',
  accounts: [personal, work, moderator],
  current: 1,
  second: 2,
  switching: null,
  incomplete: [],
};

test('only accounts beside the first one have limits', () => {
  assert.deepEqual(notesOf(menu, personal), []);
  assert.deepEqual(notesOf(menu, work), ['No notifications']);
  assert.deepEqual(notesOf(menu, moderator), ['Replaces Work']);
  assert.deepEqual(notesOf({ ...menu, second: null }, moderator), ['No notifications']);
});

test('an account that cannot be kept completely says so', () => {
  const [, note] = notesOf({ ...menu, incomplete: [5] }, moderator);
  assert.equal(note, 'After a switch, you may have to sign in again');
});

test('a suggested name is never taken', () => {
  assert.equal(suggestName([personal]), 'Account 2');
  assert.equal(suggestName([personal, { id: 7, name: 'Account 3' }]), 'Account 4');
});
