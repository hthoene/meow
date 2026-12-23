import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { PageVisit } from '../protocol.ts';
import { appendList, groupByDay } from './days.ts';

function visit(url: string, day: number, hour: number, icon: number | null = null): PageVisit {
  return { url, title: '', icon, at: new Date(2026, 11, day, hour).getTime() };
}

test('a page appears once per day, at the time of its last visit', () => {
  const visits = [visit('a', 20, 9), visit('b', 20, 8), visit('a', 20, 0), visit('a', 19, 23)];
  const days = groupByDay(visits);
  assert.deepEqual(
    days.map((day) => day.visits),
    [[visits[0], visits[1]], [visits[3]]],
  );
  assert.equal(days[0]?.start, visits[2]?.at);
  assert.equal(days[1]?.end, days[0]?.start);
});

test('the parts of a list keep their icons', () => {
  const part = (icon: string) => ({
    number: 1,
    visits: [visit('a', 20, 9, 0), visit('b', 20, 8)],
    closed: [],
    icons: [icon],
    next: null,
  });
  const list = appendList(part('one'), part('two'));
  assert.deepEqual(
    list.visits.map(({ icon }) => icon),
    [0, null, 1, null],
  );
  assert.deepEqual(list.icons, ['one', 'two']);
});
