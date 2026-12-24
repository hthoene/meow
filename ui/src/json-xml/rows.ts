/** The rows that a document is shown as, each a part of its text. */

const FIRST_CAPACITY = 1024;
/** Chromium cuts off pages that are higher than this many rows. */
export const MOST_ROWS = 1_500_000;

/** The document has more rows than fit on a page. */
export class TooLong extends Error {}

/**
 * Typed arrays instead of an object for each row, because a large document has hundreds of thousands. The
 * text itself stays in one piece, so nothing in it can change by accident.
 */
export class Rows {
  length = 0;
  /** Where the part of the text begins and ends. */
  starts = new Uint32Array(FIRST_CAPACITY);
  ends = new Uint32Array(FIRST_CAPACITY);
  depths = new Uint16Array(FIRST_CAPACITY);
  /** For a row that opens a group the row that closes it, and for that one the number of entries. */
  links = new Uint32Array(FIRST_CAPACITY);
  /** The numbers in front of the rows if they are not counted from 1. Rows with 0 continue the one before. */
  numbers: Uint32Array | null = null;

  add(start: number, end: number, depth: number): number {
    const row = this.length;
    if (row === MOST_ROWS) throw new TooLong();
    if (row === this.starts.length) this.grow();
    this.starts[row] = start;
    this.ends[row] = end;
    this.depths[row] = Math.min(depth, 0xffff);
    this.length += 1;
    return row;
  }

  start(row: number): number {
    return this.starts[row] ?? 0;
  }

  end(row: number): number {
    return this.ends[row] ?? 0;
  }

  depth(row: number): number {
    return this.depths[row] ?? 0;
  }

  /** The row that closes this one, or 0 if it opens nothing. */
  closing(row: number): number {
    const link = this.links[row] ?? 0;
    return link > row ? link : 0;
  }

  /** How many entries are between a row and the one that closes it. */
  entries(row: number): number {
    return this.links[this.closing(row)] ?? 0;
  }

  close(opening: number, closing: number, entries: number): void {
    this.links[opening] = closing;
    this.links[closing] = entries;
  }

  number(row: number): number {
    return this.numbers === null ? row + 1 : (this.numbers[row] ?? 0);
  }

  /** The last row that begins at or before a place in the text. */
  at(place: number): number {
    let low = 0;
    let high = this.length;
    while (high - low > 1) {
      const middle = (low + high) >>> 1;
      if (this.start(middle) <= place) low = middle;
      else high = middle;
    }
    return low;
  }

  private grow(): void {
    const longer = <T extends Uint32Array | Uint16Array>(array: T, copy: T): T => {
      copy.set(array);
      return copy;
    };
    const capacity = this.length * 2;
    this.starts = longer(this.starts, new Uint32Array(capacity));
    this.ends = longer(this.ends, new Uint32Array(capacity));
    this.depths = longer(this.depths, new Uint16Array(capacity));
    this.links = longer(this.links, new Uint32Array(capacity));
  }
}
