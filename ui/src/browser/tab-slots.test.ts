import assert from 'node:assert/strict';
import { test } from 'node:test';

import { makeRoom, placeDragged, scrollSpeed } from './tab-slots.ts';

const slots = [0, 100, 200, 300].map((start) => ({ start, size: 100 }));

test('a dragged tab takes the slot it covers most', () => {
  assert.deepEqual(placeDragged(149, slots, 0), { start: 149, slot: 1 });
  assert.deepEqual(placeDragged(151, slots, 0), { start: 151, slot: 2 });
  assert.deepEqual(placeDragged(149, slots, 3), { start: 149, slot: 1 });
});

test('a dragged tab stays within the row', () => {
  assert.deepEqual(placeDragged(-80, slots, 1), { start: 0, slot: 0 });
  assert.deepEqual(placeDragged(900, slots, 1), { start: 300, slot: 3 });
});

test('a tab passes a wide group once it covers half of it', () => {
  const wide = [
    { start: 0, size: 100 },
    { start: 100, size: 400 },
    { start: 500, size: 50 },
  ];
  assert.equal(placeDragged(199, wide, 0).slot, 0);
  assert.equal(placeDragged(201, wide, 0).slot, 1);
  assert.equal(placeDragged(60, wide, 1).slot, 1);
  assert.equal(placeDragged(49, wide, 1).slot, 0);
  assert.deepEqual(placeDragged(900, wide, 1), { start: 150, slot: 2 });
});

test('only the tabs between the old and the new place make room', () => {
  const shifts = (from: number, to: number) => [0, 1, 2, 3].map((tab) => makeRoom(tab, from, to));
  assert.deepEqual(shifts(0, 2), [0, -1, -1, 0]);
  assert.deepEqual(shifts(3, 1), [0, 1, 1, 0]);
  assert.deepEqual(shifts(2, 2), [0, 0, 0, 0]);
});

test('scrolling gets faster towards the ends of the list', () => {
  assert.equal(scrollSpeed(300, 600, 40), 0);
  assert.equal(scrollSpeed(20, 600, 40), -0.5);
  assert.equal(scrollSpeed(-50, 600, 40), -1);
  assert.equal(scrollSpeed(590, 600, 40), 0.75);
});
