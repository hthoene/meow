import assert from 'node:assert/strict';
import { test } from 'node:test';

import type { Bookmark, BookmarkId } from '../protocol.ts';
import { canMove, dropOn, placeBeside } from './drop.ts';
import { BookmarkTree } from './tree.ts';

const folder = (id: BookmarkId, inside: BookmarkId | null = null): Bookmark => ({
  id,
  folder: inside,
  name: `Folder ${String(id)}`,
  content: { type: 'folder' },
});
const page = (id: BookmarkId, inside: BookmarkId | null = null): Bookmark => ({
  id,
  folder: inside,
  name: `Page ${String(id)}`,
  content: { type: 'page', url: `https://${String(id)}.example/`, icon: null },
});

/** 1 (2 (3), 4), 5, 6 */
const tree = new BookmarkTree({
  entries: [folder(1), page(5), page(6), folder(2, 1), page(4, 1), page(3, 2)],
  icons: [],
});
const idsOf = (entries: Bookmark[]) => entries.map(({ id }) => id);
const rowsWith = (...open: BookmarkId[]) => tree.rows(tree.childrenOf(null), new Set(open));

test('shows the content of open folders below them', () => {
  const describe = (...open: BookmarkId[]) =>
    rowsWith(...open).map(({ entry, depth }) => `${'-'.repeat(depth)}${String(entry.id)}`);
  assert.deepEqual(describe(), ['1', '5', '6']);
  assert.deepEqual(describe(2), ['1', '5', '6']);
  assert.deepEqual(describe(1, 2), ['1', '-2', '--3', '-4', '5', '6']);
});

test('knows the folders around an entry', () => {
  assert.deepEqual(idsOf(tree.foldersOf(3)), [1, 2]);
  assert.deepEqual(idsOf(tree.folders()), [1, 2]);
  assert.equal(tree.isWithin(3, 1), true);
  assert.equal(tree.isWithin(1, 1), true);
  assert.equal(tree.isWithin(5, 1), false);
});

test('drops beside pages and into folders', () => {
  const rows = rowsWith(1);
  const at = (row: number, part: number) => {
    const drop = dropOn(rows, row, part);
    return drop && [drop.side, drop.at, drop.place.folder, drop.place.before];
  };
  assert.deepEqual(at(0, 0.1), ['before', 1, null, 1]);
  assert.deepEqual(at(0, 0.5), ['into', 1, 1, null]);
  // Below an open folder begins its content.
  assert.deepEqual(at(0, 0.9), ['before', 2, 1, 2]);
  assert.deepEqual(at(1, 0.9), ['after', 2, 1, 4]);
  assert.deepEqual(at(2, 0.9), ['after', 4, 1, null]);
  assert.deepEqual(at(3, 0.4), ['before', 5, null, 5]);
  assert.deepEqual(at(4, 0.6), ['after', 6, null, null]);
  assert.deepEqual(at(5, 0.6), null);
  // Below an open folder at the end, the list itself goes on.
  const inside = tree.rows([folder(1)], new Set([1]));
  assert.deepEqual(dropOn(inside, 2, 1)?.place, { folder: null, before: null });
  assert.deepEqual(dropOn(inside, 2, 0.9)?.place, { folder: 1, before: null });
});

test('drops at the end of a cut list in front of what follows', () => {
  const rows = rowsWith().slice(0, 2);
  assert.deepEqual(dropOn(rows, 1, 1, 6)?.place, { folder: null, before: 6 });
});

test('moves an entry by one place within its folder', () => {
  const top = tree.childrenOf(null);
  assert.deepEqual(placeBeside(top, 5, -1), { folder: null, before: 1 });
  assert.deepEqual(placeBeside(top, 1, 1), { folder: null, before: 6 });
  assert.deepEqual(placeBeside(top, 5, 1), { folder: null, before: null });
  assert.equal(placeBeside(top, 6, 1), null);
  assert.equal(placeBeside(top, 1, -1), null);
});

test('only moves where something changes and never into itself', () => {
  assert.equal(canMove(tree, 1, { folder: 2, before: null }), false);
  assert.equal(canMove(tree, 1, { folder: 1, before: null }), false);
  assert.equal(canMove(tree, 5, { folder: null, before: 5 }), false);
  assert.equal(canMove(tree, 5, { folder: null, before: 6 }), false);
  assert.equal(canMove(tree, 5, { folder: null, before: 1 }), true);
  assert.equal(canMove(tree, 5, { folder: 2, before: null }), true);
});
