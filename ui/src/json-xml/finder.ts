/** Marks what the search bar of the browser looks for, and goes from one hit to the next. */

import { findAll, firstFrom, NO_HITS } from './search.ts';
import type { Sheet } from './sheet.ts';

const HIT = 'meow-json-xml-hit';
const CURRENT = 'meow-json-xml-current';

export type Step = 'stay' | 'next' | 'previous';

export interface Found {
  count: number;
  /** Counted from 1, or 0 without any. */
  current: number;
  /** Where the current one is, if there is one. */
  place: DOMRect | null;
}

export class Finder {
  private readonly text: string;
  private sheet: Sheet;
  private wanted = '';
  private hits = NO_HITS;
  private current = 0;

  constructor(text: string, sheet: Sheet) {
    this.text = text;
    this.sheet = sheet;
  }

  /** The same text in other rows. */
  use(sheet: Sheet): void {
    this.sheet = sheet;
    this.mark();
  }

  find(wanted: string, step: Step): Found {
    if (wanted !== this.wanted) {
      this.wanted = wanted;
      this.hits = findAll(this.text, wanted);
      const next = firstFrom(this.hits.starts, this.sheet.firstVisiblePlace());
      this.current = next < this.hits.starts.length ? next : 0;
    } else if (step !== 'stay') {
      const { length } = this.hits.starts;
      this.current = (this.current + (step === 'next' ? 1 : length - 1)) % Math.max(length, 1);
    }
    const count = this.hits.starts.length;
    if (count === 0) {
      this.mark();
      return { count, current: 0, place: null };
    }
    return { count, current: this.current + 1, place: this.show() };
  }

  /** The user can go on from the current hit if it is selected. */
  stop(isKept: boolean): void {
    const hit = isKept ? this.range() : null;
    if (hit) {
      const selection = getSelection();
      selection?.removeAllRanges();
      selection?.addRange(hit);
    }
    this.wanted = '';
    this.hits = NO_HITS;
    this.mark();
  }

  /** Marks the hits in everything that is drawn. */
  mark(): void {
    const { starts, ends } = this.hits;
    const others = new Highlight();
    const current = new Highlight();
    for (const { node, from } of starts.length === 0 ? [] : this.sheet.pieces()) {
      const to = from + node.length;
      // The first one that ends in this piece or behind it.
      for (
        let hit = firstFrom(ends, from + 1);
        hit < starts.length && (starts[hit] ?? 0) < to;
        hit += 1
      ) {
        const range = new StaticRange({
          startContainer: node,
          startOffset: Math.max((starts[hit] ?? 0) - from, 0),
          endContainer: node,
          endOffset: Math.min((ends[hit] ?? 0) - from, node.length),
        });
        (hit === this.current ? current : others).add(range);
      }
    }
    CSS.highlights.set(HIT, others);
    CSS.highlights.set(CURRENT, current);
  }

  /** Brings the current hit into view and returns its place. */
  private show(): DOMRect | null {
    this.sheet.reveal(this.hits.starts[this.current] ?? 0);
    this.mark();
    const place = this.place();
    if (place && (place.top < 0 || place.bottom > innerHeight)) {
      scrollBy({ top: place.top - innerHeight / 3, behavior: 'instant' });
      this.sheet.draw();
    }
    return this.place();
  }

  private place(): DOMRect | null {
    return this.range()?.getBoundingClientRect() ?? null;
  }

  private range(): Range | null {
    const [hit] = CSS.highlights.get(CURRENT) ?? [];
    if (!hit) return null;
    const range = document.createRange();
    range.setStart(hit.startContainer, hit.startOffset);
    range.setEnd(hit.endContainer, hit.endOffset);
    return range;
  }
}
