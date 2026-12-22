import assert from 'node:assert/strict';
import { test } from 'node:test';

import { profileLetter, profileName } from './mark.ts';

const profile = (name: string) => ({ id: 3, look: { name, symbol: null, color: null } });

test('a profile without a name is told apart by its number', () => {
  assert.equal(profileName(profile('')), 'Profile 3');
  assert.equal(profileLetter(profile('')), '3');
});

test('the first letter stays whole', () => {
  assert.equal(profileLetter(profile('work')), 'W');
  assert.equal(profileLetter(profile('👩‍🎨 Art')), '👩‍🎨');
});
