import { tabNavigationTarget } from '@slop2gether/theme/components/tabs.mjs';

import { byId, setAttribute, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, Tab, TabId, TabPlacement, UiEvent } from '../protocol.ts';
import { BarUse } from './bar-use.ts';
import { EntryView } from './entry-view.ts';
import { TabDrag, zoneOf } from './tab-drag.ts';
import { arrange, isEntry, type Entry } from './tab-order.ts';
import { pointOf, TabView, tabTitle } from './tab-view.ts';

/** So many tabs on each side of the visible one are enough to fill a window. */
const FIRST_TABS = 60;

/**
 * The row or list of tabs. Arrow keys move the focus, or the tab together with Ctrl and Shift. Enter
 * switches, Delete closes.
 */
export class TabBar {
  readonly #list = byId('tabs', HTMLElement);
  readonly #views = new Map<TabId, TabView>();
  readonly #entries = new Map<string, EntryView>();
  readonly #status = byId('tab-status', HTMLElement);
  readonly #send: SendCommand;
  readonly #drag: TabDrag;
  #active: TabId | null = null;
  #latest: BrowserState | null = null;
  #tabStop: HTMLButtonElement | undefined;
  #placement: TabPlacement | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#drag = new TabDrag(this.#list, {
      started: () => {
        send({ type: 'focusInterface' });
      },
      dropped: (tab, before) => {
        this.#move(tab, before);
      },
      ended: () => {
        if (this.#active !== null) send({ type: 'activateTab', id: this.#active });
      },
    });
    byId('new-tab', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'newTab' });
    });
    const row = byId('tab-row', HTMLElement);
    new BarUse(row, this.#list, send);
    row.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      send({ type: 'openTabMenu', topic: { type: 'bar' }, anchor: pointOf(event) });
    });
    this.#list.addEventListener('keydown', (event) => {
      if (!(event.target instanceof HTMLButtonElement)) return;
      if (this.#moveWithKey(event)) {
        event.preventDefault();
        return;
      }
      const target = tabNavigationTarget(event.target, event);
      if (!target) return;
      event.preventDefault();
      target.focus();
    });
    this.#list.addEventListener('focusin', (event) => {
      this.#setTabStop(event.target);
    });
    this.#list.addEventListener('focusout', (event) => {
      if (this.#list.contains(event.relatedTarget as Node | null)) return;
      this.#setTabStop(this.#activeButton());
    });
    this.#list.addEventListener(
      'wheel',
      (event) => {
        if (event.deltaX === 0) this.#list.scrollLeft += event.deltaY;
      },
      { passive: true },
    );
  }

  render(state: BrowserState, event: UiEvent): void {
    this.#latest = state;
    const { tabs: placement } = state.appearance.layout;
    this.#drag.setVertical(placement !== 'top');
    const isMove = event.type === 'tabMoved';
    if (isMove || (this.#drag.active && ['tabOpened', 'tabClosed'].includes(event.type))) {
      this.#drag.glide(() => {
        if (isMove && this.#drag.isDropped(this.#views.get(event.id)?.element)) this.#drag.finish();
        this.#renderTabs(state, placement);
        if (isMove) this.#reveal(this.#views.get(event.id)?.button);
      });
    } else if (this.#views.size === 0 && state.tabs.length > 2 * FIRST_TABS) {
      this.#renderInSteps(state, placement);
    } else {
      this.#renderTabs(state, placement);
      this.#drag.redraw();
    }
    if (isMove) this.#announce(state, event.id);
  }

  /** Shows the window with the tabs that fit into it before it adds the others. */
  #renderInSteps(state: BrowserState, placement: TabPlacement): void {
    const items = arrange(state.tabs);
    const active = items.findIndex((item) => !isEntry(item) && item.id === state.activeTab);
    const start = Math.max(0, active - FIRST_TABS);
    this.#renderTabs(state, placement, items.slice(start, active + FIRST_TABS));
    requestAnimationFrame(() => {
      setTimeout(() => {
        // An event may have added them already.
        if (this.#latest === state) this.#renderTabs(state, placement);
        this.#reveal(this.#activeButton());
      });
    });
  }

  #renderTabs(state: BrowserState, placement: TabPlacement, items = arrange(state.tabs)): void {
    const focusedIndex = this.#focusedIndex();
    this.#removeGone(items);
    items.forEach((item, index) => {
      if (isEntry(item)) {
        const view = this.#entries.get(item.name) ?? this.#openEntry(item.name);
        this.#place(view.element, index);
        view.render(item);
      } else {
        const view = this.#views.get(item.id) ?? this.#open(item);
        this.#place(view.element, index);
        view.render(item, item.id === state.activeTab);
      }
    });
    setAttribute(this.#list, 'aria-orientation', placement === 'top' ? 'horizontal' : 'vertical');
    const switched = this.#active !== state.activeTab || this.#placement !== placement;
    this.#placement = placement;
    this.#active = state.activeTab;
    const button = this.#activeButton();
    if (switched && !this.#drag.active) this.#reveal(button);
    if (focusedIndex >= 0 && this.#focusedIndex() < 0) this.#focusNear(focusedIndex);
    if (this.#focusedIndex() < 0) this.#setTabStop(button);
  }

  #place(tab: HTMLElement, index: number): void {
    const place = this.#list.children[index] ?? null;
    if (place === tab) return;
    // Unlike inserting it again, a move keeps the focus and running animations.
    if (tab.isConnected) this.#list.moveBefore(tab, place);
    else this.#list.insertBefore(tab, place);
  }

  #reveal(button: HTMLButtonElement | undefined): void {
    button?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  /** Tells the place among the tabs that the bar shows. */
  #announce({ tabs }: BrowserState, id: TabId): void {
    const shown = tabs.filter(({ gathered }) => gathered === null);
    const index = shown.findIndex((tab) => tab.id === id);
    const tab = shown[index];
    if (tab) setText(this.#status, texts().tabMoved(tabTitle(tab), index + 1, shown.length));
  }

  /** Returns whether the key moves a tab, even if it is already at the end. */
  #moveWithKey(event: KeyboardEvent): boolean {
    if (!event.ctrlKey || !event.shiftKey || event.altKey || event.metaKey) return false;
    const top = this.#placement === 'top';
    const isBack = event.key === (top ? 'ArrowLeft' : 'ArrowUp');
    if (!isBack && event.key !== (top ? 'ArrowRight' : 'ArrowDown')) return false;
    const tab = this.#list.children[this.#focusedIndex()];
    const neighbour = isBack ? tab?.previousElementSibling : tab?.nextElementSibling;
    if (tab && neighbour && zoneOf(tab) === zoneOf(neighbour)) {
      this.#move(tab, isBack ? neighbour : neighbour.nextElementSibling);
    }
    return true;
  }

  #move(tab: Element, before: Element | null): void {
    const idOf = (element: Element | null): TabId | null =>
      [...this.#views.values()].find((view) => view.element === element)?.id ?? null;
    const id = idOf(tab);
    if (id !== null) this.#send({ type: 'moveTab', id, before: idOf(before) });
  }

  #focusedIndex(): number {
    const focused = document.activeElement?.closest('.meow-tab');
    return focused ? [...this.#list.children].indexOf(focused) : -1;
  }

  /** Moves the focus to the neighbour when the focused tab was closed. */
  #focusNear(index: number): void {
    const tab = this.#list.children[index] ?? this.#list.lastElementChild;
    tab?.querySelector('button')?.focus();
  }

  #open(tab: Tab): TabView {
    const view = new TabView(tab, this.#send);
    this.#views.set(tab.id, view);
    return view;
  }

  #openEntry(name: string): EntryView {
    const view = new EntryView(name, this.#send);
    this.#entries.set(name, view);
    return view;
  }

  #removeGone(items: (Tab | Entry)[]): void {
    const shown = new Set(items.map((item) => (isEntry(item) ? item.name : item.id)));
    for (const views of [this.#views, this.#entries] as Map<
      TabId | string,
      TabView | EntryView
    >[]) {
      for (const [key, view] of views) {
        if (shown.has(key)) continue;
        view.element.remove();
        views.delete(key);
      }
    }
  }

  #activeButton(): HTMLButtonElement | undefined {
    return this.#active === null ? undefined : this.#views.get(this.#active)?.button;
  }

  /** Keeps exactly one tab reachable with the Tab key. */
  #setTabStop(target: EventTarget | null | undefined): void {
    if (target === this.#tabStop) return;
    if (this.#tabStop) this.#tabStop.tabIndex = -1;
    const button = target instanceof HTMLButtonElement ? target : undefined;
    if (button) button.tabIndex = 0;
    this.#tabStop = button;
  }
}
