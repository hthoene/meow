import { byId, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { UiEvent } from '../protocol.ts';
import { onMenuClick } from './anchor.ts';
import { isGroup, type Item } from './tab-order.ts';

/** Rounded lengths must not make the button come and go, in pixels. */
const TOLERANCE = 1;

/** Tells how many tabs are beyond the edges of the bar. The button with the number opens the list of all. */
export class TabOverflow {
  readonly #list: HTMLElement;
  readonly #button = byId('tab-list', HTMLButtonElement);
  readonly #number = byId('hidden-tabs', HTMLElement);
  #items: readonly Item[] = [];
  #total = 0;

  constructor(list: HTMLElement, send: SendCommand) {
    this.#list = list;
    onMenuClick(this.#button, (anchor) => {
      send({ type: 'openMenu', menu: 'tabList', anchor });
    });
    list.addEventListener(
      'scroll',
      () => {
        this.#count();
      },
      { passive: true },
    );
  }

  isOpenedBy(event: UiEvent): boolean {
    if (event.type !== 'menuShown') return false;
    const isOpen = event.menu?.type === 'tabList';
    this.#button.toggleAttribute('data-open', isOpen);
    return isOpen;
  }

  /**
   * The list shows `items` now, which are `total` tabs with those in folded groups. Returns whether the button
   * has appeared and taken room from them.
   */
  render(items: readonly Item[], total: number, isStill: boolean): boolean {
    this.#items = items;
    this.#total = total;
    return this.fit(isStill);
  }

  /** The room has changed. While the bar has to stay still, no button pushes the others away. */
  fit(isStill: boolean): boolean {
    const wasHidden = this.#button.hidden;
    this.#reserve();
    this.#button.hidden = !this.#isNeeded(isStill || this.#button.hasAttribute('data-open'));
    this.#count();
    return wasHidden && !this.#button.hidden;
  }

  /** Decides by the room that the tabs have without the button, so its own width changes nothing. */
  #isNeeded(isStill: boolean): boolean {
    const { children, clientWidth, ariaOrientation } = this.#list;
    const last = children[this.#items.length - 1];
    if (ariaOrientation === 'vertical' || !(last instanceof HTMLElement)) return false;
    // Unlike the scrollable width, this leaves out where tabs glide or are dragged.
    const beyond = last.offsetLeft + last.offsetWidth - clientWidth;
    if (this.#button.hidden) return !isStill && beyond > TOLERANCE;
    return beyond > (isStill ? 0 : this.#ownWidth() - TOLERANCE);
  }

  #ownWidth(): number {
    const row = this.#button.parentElement;
    const gap = row ? Number.parseFloat(getComputedStyle(row).columnGap) : 0;
    const margin = Number.parseFloat(getComputedStyle(this.#button).marginInlineEnd);
    return this.#button.getBoundingClientRect().width + margin + gap;
  }

  #count(): void {
    if (this.#button.hidden) return;
    // Two tabs that are cut off by less than half are still beyond the edges.
    const count = Math.max(1, this.#total - this.#countVisible());
    setText(this.#number, String(count));
    setLabel(this.#button, texts().hiddenTabs(count));
    this.#reserve();
  }

  /** Keeps room for the longest number, so that the tabs do not move while it changes. */
  #reserve(): void {
    const digits = this.#number.textContent.length;
    const { style } = this.#button;
    style.setProperty('--digits', String(digits));
    style.setProperty('--spare-digits', String(String(this.#total).length - digits));
  }

  /** At least half of a tab has to be visible. A folded group stands for all of its tabs. */
  #countVisible(): number {
    const { scrollLeft, clientWidth, children } = this.#list;
    const isVisible = (part: Element | undefined, offset: number): boolean => {
      if (!(part instanceof HTMLElement)) return false;
      const middle = offset + part.offsetLeft + part.offsetWidth / 2 - scrollLeft;
      return middle >= 0 && middle <= clientWidth;
    };
    let count = 0;
    this.#items.forEach((item, index) => {
      const part = children[index];
      if (!isGroup(item)) {
        if (isVisible(part, 0)) count += 1;
      } else if (item.tabs.length === 0) {
        if (isVisible(part, 0)) count += item.members.length;
      } else if (part instanceof HTMLElement) {
        const tabs = [...part.children].slice(1, item.tabs.length + 1);
        count += tabs.filter((tab) => isVisible(tab, part.offsetLeft)).length;
      }
    });
    return count;
  }
}
