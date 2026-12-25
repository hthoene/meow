import assert from 'node:assert/strict';
import { test } from 'node:test';
import { continued } from './continued.ts';

void test('a completed address stays while the user types its letters', () => {
  assert.equal(continued('lamps.example', 'la'), 'lamps.example');
  assert.equal(continued('lamps.example', 'LA'), 'LAmps.example');
  assert.equal(continued('lamps.example', 'li'), null);
  assert.equal(continued('lamps.example', 'lamps.example'), null);
  assert.equal(continued(null, 'l'), null);
});
