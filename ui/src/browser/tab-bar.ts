import { tabNavigationTarget } from '@slop2gether/theme/components/tabs.mjs';

import { byId, setAttribute, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, TabId, TabPlacement, UiEvent } from '../protocol.ts';
import { TabDrag } from './tab-drag.ts';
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
    byId('tab-row', HTMLElement).addEventListener('contextmenu', (event) => {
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
    if (isMove) this.#announce(state, event.index);
  }

  /** Shows the window with the tabs that fit into it before it adds the others. */
  #renderInSteps(state: BrowserState, placement: TabPlacement): void {
    const active = state.tabs.findIndex((tab) => tab.id === state.activeTab);
    const start = Math.max(0, active - FIRST_TABS);
    this.#renderTabs({ ...state, tabs: state.tabs.slice(start, active + FIRST_TABS) }, placement);
    requestAnimationFrame(() => {
      setTimeout(() => {
        // An event may have added them already.
        if (this.#latest === state) this.#renderTabs(state, placement);
        this.#reveal(this.#activeButton());
      });
    });
  }

  #renderTabs(state: BrowserState, placement: TabPlacement): void {
    const focusedIndex = this.#focusedIndex();
    this.#removeClosed(state);
    state.tabs.forEach((tab, index) => {
      const view = this.#views.get(tab.id) ?? this.#open(new TabView(tab, this.#send), tab.id);
      this.#place(view.element, index);
      view.render(tab, tab.id === state.activeTab);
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

  #announce({ tabs }: BrowserState, index: number): void {
    const tab = tabs[index];
    if (tab) setText(this.#status, texts().tabMoved(tabTitle(tab), index + 1, tabs.length));
  }

  /** Returns whether the key moves a tab, even if it is already at the end. */
  #moveWithKey(event: KeyboardEvent): boolean {
    if (!event.ctrlKey || !event.shiftKey || event.altKey || event.metaKey) return false;
    const top = this.#placement === 'top';
    const isBack = event.key === (top ? 'ArrowLeft' : 'ArrowUp');
    if (!isBack && event.key !== (top ? 'ArrowRight' : 'ArrowDown')) return false;
    const tab = this.#list.children[this.#focusedIndex()];
    const neighbour = isBack ? tab?.previousElementSibling : tab?.nextElementSibling;
    if (tab && neighbour) this.#move(tab, isBack ? neighbour : neighbour.nextElementSibling);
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

  #open(view: TabView, id: TabId): TabView {
    this.#views.set(id, view);
    return view;
  }

  #removeClosed(state: BrowserState): void {
    const open = new Set(state.tabs.map((tab) => tab.id));
    for (const [id, view] of this.#views) {
      if (open.has(id)) continue;
      view.element.remove();
      this.#views.delete(id);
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
