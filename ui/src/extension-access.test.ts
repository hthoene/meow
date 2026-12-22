import assert from 'node:assert/strict';
import { test } from 'node:test';
import { describeAccess } from './extension-access.ts';

const NOTHING = { allSites: false, sites: [], permissions: [], other: [] };

test('everything an extension may do is named', () => {
  const text = describeAccess({
    allSites: false,
    sites: ['*.example.org', 'example.org', 'example.com'],
    permissions: ['readHistory'],
    other: ['usbDevices'],
  });
  assert.match(text, /example\.org, example\.com · .+ · .*usbDevices/);
  assert.equal(describeAccess(NOTHING), 'Needs no access to websites or your data.');
});

test('a long list of websites is shortened, but says how many are missing', () => {
  const sites = Array.from({ length: 9 }, (_, index) => `site${String(index)}.example`);
  assert.match(describeAccess({ ...NOTHING, sites }), /site4\.example, 4 more$/);
});
