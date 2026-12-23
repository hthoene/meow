/** A short way out of the bar and back does not end the hold. */
const REST = 300;
/** What happens so long after a press has another cause. */
const EFFECT_LIMIT = 2000;
/** So many tabs all have their smallest width anyway. */
const MAX_TABS = 200;

/**
 * Keeps the bar still after a press in it, so that the next one meets what the user sees. It ends when the
 * pointer leaves the bar or the user types elsewhere.
 */
export class BarHold {
  readonly #list: HTMLElement;
  readonly #released: () => void;
  readonly #kept = new Set<HTMLElement>();
  #press: { at: number; x: number } | null = null;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(row: HTMLElement, list: HTMLElement, released: () => void) {
    this.#list = list;
    this.#released = released;
    row.addEventListener(
      'pointerdown',
      ({ clientX }) => {
        this.#press = { at: performance.now(), x: clientX };
      },
      { capture: true },
    );
    row.addEventListener('pointerenter', () => {
      clearTimeout(this.#timer);
    });
    row.addEventListener('pointerleave', () => {
      if (!this.#press) return;
      clearTimeout(this.#timer);
      this.#timer = setTimeout(() => {
        this.#release();
      }, REST);
    });
    // Someone who types an address left the pointer where it was.
    document.addEventListener('keydown', ({ target }) => {
      if (this.#press && !(target instanceof Node && list.contains(target))) this.#release();
    });
  }

  get active(): boolean {
    return this.#press !== null;
  }

  /** Another tab is visible now. If that comes from the keyboard or a page, the pointer only rests here. */
  noteSwitch(): void {
    if (this.#press && performance.now() - this.#press.at > EFFECT_LIMIT) this.end();
  }

  /** Tabs give way to others that appear, but only behind the pointer. */
  keepBeforePointer(): void {
    const { x } = this.#press ?? { x: 0 };
    this.#keep((item) => item.getBoundingClientRect().left <= x);
  }

  /** The next tab moves under the pointer when one closes, with its close button at the same place. */
  keepAll(): void {
    this.#keep(() => true);
  }

  end(): void {
    clearTimeout(this.#timer);
    this.#press = null;
    for (const element of this.#kept) release(element);
    this.#kept.clear();
  }

  #release(): void {
    this.end();
    this.#released();
  }

  #keep(isMeant: (item: Element) => boolean): void {
    const tabs = [
      ...this.#list.querySelectorAll<HTMLElement>('.meow-tab:not([data-pinned], .meow-group-head)'),
    ];
    if (tabs.length > MAX_TABS) return;
    const widths = new Map<HTMLElement, number>();
    for (const tab of tabs) {
      const group = tab.closest<HTMLElement>('.meow-group');
      if (!isMeant(group ?? tab)) continue;
      widths.set(tab, tab.getBoundingClientRect().width);
      if (group) widths.set(group, group.getBoundingClientRect().width);
    }
    for (const element of this.#kept) if (!widths.has(element)) release(element);
    this.#kept.clear();
    for (const [element, width] of widths) {
      this.#kept.add(element);
      element.toggleAttribute('data-kept', true);
      if (element.matches('.meow-tab')) element.style.inlineSize = `${String(width)}px`;
    }
  }
}

function release(element: HTMLElement): void {
  element.removeAttribute('data-kept');
  element.style.removeProperty('inline-size');
}
