import type { Lengths } from './open-groups.ts';

/** The sizes in the styles that the length of the tabs depends on. */
const SIZES = [
  '--tab-width',
  '--pinned-tab-width',
  '--tab-height',
  '--group-head-width',
  '--folded-group-width',
  '--sign-width',
  '--group-gap',
  '--side-gap',
] as const;

// Only registered properties can be read in pixels.
for (const name of SIZES) {
  CSS.registerProperty({ name, syntax: '<length>', inherits: true, initialValue: '0px' });
}

/** Knows how much room the tabs have. It measures only when the bar changes, and never a tab. */
export class BarRoom {
  readonly #row: HTMLElement;
  readonly #list: HTMLElement;
  #lengths: Lengths | null = null;

  /** `changed` runs before the next frame is drawn. */
  constructor(row: HTMLElement, list: HTMLElement, changed: (isFirst: boolean) => void) {
    this.#row = row;
    this.#list = list;
    const observer = new ResizeObserver(() => {
      // Nobody sees the bar yet.
      if (row.clientWidth === 0) return;
      const isFirst = this.#lengths === null;
      this.#lengths = this.#measure();
      changed(isFirst);
    });
    for (const part of [row, ...row.children]) if (this.#isFixed(part)) observer.observe(part);
  }

  /** Null until the bar is visible. */
  get lengths(): Lengths | null {
    return this.#lengths;
  }

  /**
   * The button for hidden tabs depends on the tabs itself. It only appears when groups have no room to open
   * even without it.
   */
  #isFixed(part: Element): boolean {
    return part !== this.#list && part.id !== 'tab-list';
  }

  #measure(): Lengths {
    const styles = getComputedStyle(this.#row);
    const size = (name: (typeof SIZES)[number]): number =>
      Number.parseFloat(styles.getPropertyValue(name));
    if (styles.flexDirection === 'column') {
      const gap = size('--side-gap');
      const row = size('--tab-height') + gap;
      return {
        available: this.#available(styles, 'height') + gap,
        ...{ tab: row, pinned: row, signedPinned: row, head: row, folded: row },
        ...{ sign: 0, groupGap: 0 },
      };
    }
    return {
      available: this.#available(styles, 'width'),
      tab: size('--tab-width'),
      pinned: size('--pinned-tab-width'),
      signedPinned: size('--folded-group-width'),
      head: size('--group-head-width'),
      folded: size('--folded-group-width'),
      sign: size('--sign-width'),
      groupGap: size('--group-gap'),
    };
  }

  /** What the other parts of the row leave for the tabs. */
  #available(styles: CSSStyleDeclaration, side: 'width' | 'height'): number {
    const isWidth = side === 'width';
    const px = (value: string): number => Number.parseFloat(value) || 0;
    const padding = isWidth
      ? px(styles.paddingInlineStart) + px(styles.paddingInlineEnd)
      : px(styles.paddingBlockStart) + px(styles.paddingBlockEnd);
    const gap = px(isWidth ? styles.columnGap : styles.rowGap);
    let room = this.#row[isWidth ? 'clientWidth' : 'clientHeight'] - padding;
    for (const part of this.#row.children) {
      const length = part.getBoundingClientRect()[side];
      const isBeside = getComputedStyle(part).position !== 'absolute' && length > 0;
      if (this.#isFixed(part) && isBeside) room -= length + gap;
    }
    return room;
  }
}
