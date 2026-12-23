import assert from 'node:assert/strict';
import { test } from 'node:test';

import { splitAddress } from './address.ts';

test('emphasises only the domain of an address made to look like another one', () => {
  const website = { before: 'www.bank.example.', domain: 'evil.example' };
  const address = 'https://bank.example@www.bank.example.evil.example/bank.example';
  assert.deepEqual(splitAddress(address, website), {
    before: 'www.bank.example.',
    host: 'evil.example',
    after: '/bank.example',
  });
});

test('shows pages of Meow without the slash the engine appends', () => {
  const website = { before: 'meow://', domain: 'settings' };
  assert.equal(splitAddress('meow://settings/', website).host, 'meow://settings');
});

test('shows a warning without the number of the warning', () => {
  assert.equal(splitAddress('meow://warning/?12', null).host, 'meow://warning');
});
