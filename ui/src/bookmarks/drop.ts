import type { BookmarkId } from '../protocol.ts';
import type { BookmarkTree, Row } from './tree.ts';

/** A new place for an entry: in front of another one in a folder, or at its end. */
export interface Place {
  folder: BookmarkId | null;
  before: BookmarkId | null;
}

/** Where a dragged entry would go, and at which other one the user sees it. */
export interface Drop {
  place: Place;
  at: BookmarkId;
  side: 'before' | 'after' | 'into';
}

/** How much of a folder at each end stands for the place beside it. The rest puts something inside. */
const FOLDER_EDGE = 0.25;

/**
 * Finds the place for an entry that is dropped on a row, at a part of its size from 0 to 1. `next` is what
 * follows the last row without being shown.
 */
export function dropOn(
  rows: Row[],
  row: number,
  part: number,
  next: BookmarkId | null = null,
): Drop | null {
  const target = rows[row];
  if (!target) return null;
  const { entry, isOpen } = target;
  const isFolder = entry.content.type === 'folder';
  if (part < (isFolder ? FOLDER_EDGE : 0.5)) {
    return { place: { folder: entry.folder, before: entry.id }, at: entry.id, side: 'before' };
  }
  if (isFolder && part <= 1 - FOLDER_EDGE) {
    return { place: { folder: entry.id, before: null }, at: entry.id, side: 'into' };
  }
  const following = rows[row + 1];
  if (part === 1 && !following) {
    // Below the last row the list itself goes on, even if the row is in an open folder.
    const folder = rows[0]?.entry.folder ?? null;
    return { place: { folder, before: next }, at: entry.id, side: 'after' };
  }
  if (isOpen && following?.entry.folder === entry.id) {
    const place = { folder: entry.id, before: following.entry.id };
    return { place, at: following.entry.id, side: 'before' };
  }
  return { place: placeAfter(rows, row, next), at: entry.id, side: 'after' };
}

/** The place behind the row and everything in it. */
function placeAfter(rows: Row[], row: number, next: BookmarkId | null): Place {
  const folder = rows[row]?.entry.folder ?? null;
  const depth = rows[row]?.depth ?? 0;
  const sibling = rows.slice(row + 1).find((other) => other.depth <= depth);
  if (sibling) return { folder, before: sibling.depth === depth ? sibling.entry.id : null };
  return { folder, before: depth === 0 ? next : null };
}

/** The place one step up or down in the same folder, or `null` at its end. */
export function placeBeside(
  siblings: { id: BookmarkId; folder: BookmarkId | null }[],
  id: BookmarkId,
  step: 1 | -1,
): Place | null {
  const index = siblings.findIndex((entry) => entry.id === id);
  const neighbour = siblings[index + step];
  if (index < 0 || !neighbour) return null;
  const before = step < 0 ? neighbour.id : (siblings[index + 2]?.id ?? null);
  return { folder: neighbour.folder, before };
}

/** Whether an entry can go to a place and is not there already. */
export function canMove(tree: BookmarkTree, id: BookmarkId, { folder, before }: Place): boolean {
  const entry = tree.get(id);
  if (!entry || before === id || (folder !== null && tree.isWithin(folder, id))) return false;
  const siblings = tree.childrenOf(entry.folder);
  const next = siblings[siblings.indexOf(entry) + 1]?.id ?? null;
  return folder !== entry.folder || before !== next;
}
