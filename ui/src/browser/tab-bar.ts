import { tabNavigationTarget } from '@slop2gether/theme/components/tabs.mjs';

import { byId, setAttribute } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, TabId, TabPlacement } from '../protocol.ts';
import { TabView } from './tab-view.ts';

/** The row or list of tabs. Arrow keys move the focus, Enter switches, Delete closes. */
export class TabBar {
  readonly #list = byId('tabs', HTMLElement);
  readonly #views = new Map<TabId, TabView>();
  readonly #send: SendCommand;
  #active: TabId | null = null;
  #placement: TabPlacement | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    byId('new-tab', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'newTab' });
    });
    this.#list.addEventListener('keydown', (event) => {
      if (!(event.target instanceof HTMLButtonElement)) return;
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

  render(state: BrowserState): void {
    const focusedIndex = this.#focusedIndex();
    this.#removeClosed(state);
    state.tabs.forEach((tab, index) => {
      const view = this.#views.get(tab.id) ?? this.#open(new TabView(tab, this.#send), tab.id);
      const place = this.#list.children[index];
      if (place !== view.element) this.#list.insertBefore(view.element, place ?? null);
      view.render(tab, tab.id === state.activeTab);
    });
    const { tabs: placement } = state.appearance.layout;
    setAttribute(this.#list, 'aria-orientation', placement === 'top' ? 'horizontal' : 'vertical');
    const switched = this.#active !== state.activeTab || this.#placement !== placement;
    this.#placement = placement;
    this.#active = state.activeTab;
    const button = this.#activeButton();
    if (switched) button?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    if (focusedIndex >= 0 && this.#focusedIndex() < 0) this.#focusNear(focusedIndex);
    if (this.#focusedIndex() < 0) this.#setTabStop(button);
  }

  #focusedIndex(): number {
    return [...this.#list.children].findIndex((tab) => tab.contains(document.activeElement));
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
    for (const { button } of this.#views.values()) button.tabIndex = button === target ? 0 : -1;
  }
}
