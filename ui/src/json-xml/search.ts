/** Finds a text everywhere in a document, whether that part is drawn or not. */

/** More would only cost memory. */
const MOST_HITS = 500_000;

export interface Hits {
  /** Where each one begins and ends in the text. */
  starts: Uint32Array;
  ends: Uint32Array;
}

export const NO_HITS: Hits = { starts: new Uint32Array(), ends: new Uint32Array() };

/** Upper and lower case are the same, and so is every kind of space, because rows show less of it. */
export function findAll(text: string, wanted: string): Hits {
  if (wanted.trim() === '') return NO_HITS;
  const expression = new RegExp(patternOf(wanted), 'giu');
  const starts: number[] = [];
  const ends: number[] = [];
  while (starts.length < MOST_HITS) {
    const found = expression.exec(text);
    if (!found) break;
    starts.push(found.index);
    ends.push(expression.lastIndex);
  }
  return { starts: Uint32Array.from(starts), ends: Uint32Array.from(ends) };
}

function patternOf(wanted: string): string {
  const parts = wanted.split(/(\s+)/);
  const patterns = parts.map((part, index) => {
    if (index % 2 === 0) return part.replace(/[\\^$.*+?()[\]{}|/]/g, '\\$&');
    // Rows show a space behind a colon even if the text has none.
    return /[:,]$/.test(parts[index - 1] ?? '') ? '\\s*' : '\\s+';
  });
  return patterns.join('');
}

/** The first hit that begins at or behind a place, or the number of hits. */
export function firstFrom(places: Uint32Array, place: number): number {
  let low = 0;
  let high = places.length;
  while (low < high) {
    const middle = (low + high) >>> 1;
    if ((places[middle] ?? 0) < place) low = middle + 1;
    else high = middle;
  }
  return low;
}
