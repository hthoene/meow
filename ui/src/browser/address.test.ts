import assert from 'node:assert/strict';
import { test } from 'node:test';

import { splitAddress } from './address.ts';

test('emphasises the real site of an address made to look like another one', () => {
  assert.deepEqual(splitAddress('https://bank.example@evil.example/bank.example'), {
    before: '',
    host: 'evil.example',
    after: '/bank.example',
  });
});

test('shows pages of Meow without the slash the engine appends', () => {
  assert.equal(splitAddress('meow://settings/').host, 'meow://settings');
});

test('shows a warning without the number of the warning', () => {
  assert.equal(splitAddress('meow://warning/?12').host, 'meow://warning');
});
