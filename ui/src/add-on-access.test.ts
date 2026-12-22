import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  describeAddOnAccess,
  describeWebsites,
  isEmptyAccess,
  NO_ACCESS,
  withoutAccess,
} from './add-on-access.ts';
import type { AddOnAccess } from './protocol.ts';

const ACCESS: AddOnAccess = {
  permissions: ['changePages', 'controlTabs'],
  other: ['telepathy'],
  allSites: false,
  sites: ['example.org', '*.example.com'],
};

test('everything an add-on may do is named', () => {
  const text = describeAddOnAccess(ACCESS);
  assert.match(text, /^Can read .+ · see .+ · .*telepathy\. .*example\.org, \*\.example\.com$/);
  assert.match(describeAddOnAccess(NO_ACCESS), /no access/);
});

test('a long list of websites is never shortened before the user agrees', () => {
  const sites = Array.from({ length: 40 }, (_, index) => `site${String(index)}.example`);
  assert.match(describeWebsites({ ...NO_ACCESS, sites }), /site39\.example$/);
});

test('new access is told apart from what an add-on could do before', () => {
  const added: AddOnAccess = { ...NO_ACCESS, permissions: ['changePages'], sites: ['example.org'] };
  const before = withoutAccess(ACCESS, added);
  assert.deepEqual(before.permissions, ['controlTabs']);
  assert.deepEqual(before.sites, ['*.example.com']);
  assert.ok(isEmptyAccess(withoutAccess(before, ACCESS)));
});
