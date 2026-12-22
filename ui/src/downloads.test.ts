import assert from 'node:assert/strict';
import { test } from 'node:test';

import { formatDuration, formatSize, progressOf } from './downloads.ts';
import type { Download } from './protocol.ts';

Object.assign(globalThis, { document: { documentElement: { lang: 'en' } } });

function download(receivedBytes: number, totalBytes: number | null): Download {
  return {
    id: 1,
    name: '',
    state: { type: 'running' },
    receivedBytes,
    totalBytes,
    secondsLeft: null,
  };
}

test('sizes and times stay short', () => {
  assert.equal(formatSize(999), '999 byte');
  assert.equal(formatSize(300_000), '300 kB');
  assert.equal(formatSize(999_600), '1 MB');
  assert.equal(formatSize(3_440_000), '3.4 MB');
  assert.equal(formatSize(120_400_000), '120 MB');
  assert.equal(formatDuration(0), '1 sec');
  assert.equal(formatDuration(61), '2 min');
});

test('progress counts every byte and needs every size', () => {
  assert.equal(progressOf([download(1, 10), download(9, 10)]), 0.5);
  assert.equal(progressOf([download(1, 10), download(9, null)]), null);
  assert.equal(progressOf([]), null);
});
