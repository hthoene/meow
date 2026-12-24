import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';

import { chooseLanguage, LANGUAGES, plainText } from './language.ts';

test('follows the system unless a known language is configured', () => {
  assert.equal(chooseLanguage(null, 'de-AT'), 'de');
  assert.equal(chooseLanguage(null, 'fr-FR'), 'en');
  assert.equal(chooseLanguage('en', 'de-DE'), 'en');
  assert.equal(chooseLanguage('unknown', 'de-DE'), 'de');
});

test('pages only name texts that exist', async () => {
  for (const page of [
    'index.html',
    'settings.html',
    'bookmarks-menu.html',
    'find-bar.html',
    'private.html',
  ]) {
    const html = await readFile(new URL(page, import.meta.url), 'utf8');
    const names = [...html.matchAll(/data-(?:text|label|tooltip|placeholder)="([^"]*)"/g)];
    assert.ok(names.length > 0);
    for (const [, name = ''] of names) assert.ok(plainText(LANGUAGES.en, name));
  }
});

test('texts name the shortcuts that exist', () => {
  const texts = { ...LANGUAGES.en, bookmarksBarHint: 'Shows it.[ Or press {bookmarkBar}.]' };
  assert.equal(plainText(texts, 'bookmarksBarHint'), 'Shows it.');
  for (const language of Object.values(LANGUAGES)) {
    const all = JSON.stringify(language);
    const named = [...all.matchAll(/\{(\w+)\}/g)].map(([, action = '']) => action);
    assert.ok(named.length > 0);
    for (const action of named) assert.ok(action in language.browserActions, action);
  }
});
