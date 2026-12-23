import type { Suggestion } from '../protocol.ts';

export interface Part {
  text: string;
  match: boolean;
}

/** Splits a title so that the beginnings of words can be emphasised that the user has typed. */
export function splitWords(title: string, typed: string): Part[] {
  const words = typed
    .split(/\s+/)
    .map((word) => word.replace(/^[^\p{L}\p{N}]+/u, ''))
    .filter((word) => word !== '')
    .sort((a, b) => b.length - a.length)
    .map((word) => word.replace(/[\\^$.*+?()[\]{}|/-]/g, '\\$&'));
  if (words.length === 0) return [{ text: title, match: false }];
  const pattern = new RegExp(`(?<![\\p{L}\\p{N}])(${words.join('|')})`, 'giu');
  return title
    .split(pattern)
    .map((text, index) => ({ text, match: index % 2 === 1 }))
    .filter(({ text }) => text !== '');
}

/** What stands behind the title of a page. Only an insecure connection is worth a mention. */
export function shortAddress(address: string): string {
  return address.replace(/^https:\/\/(www\.)?/, '').replace(/^([^/]+)\/$/, '$1');
}

/** Whether the user can make Meow forget an entry. Tabs and bookmarks have their own places for that. */
export function isRemovable({ kind }: Suggestion): boolean {
  return kind === 'earlierSearch' || kind === 'page';
}
