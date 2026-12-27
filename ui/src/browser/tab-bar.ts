import { byId, setAttribute, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, GroupName, Tab, TabId, TabPlacement, UiEvent } from '../protocol.ts';
import { BarHold } from './bar-hold.ts';
import { BarRoom } from './bar-room.ts';
import { BarUse } from './bar-use.ts';
import { DropMark } from './drop-mark.ts';
import { GroupView } from './group-view.ts';
import { groupsThatFit } from './open-groups.ts';
import { activeTab } from './state.ts';
import { movableOf, neighboursOf, TabDrag, type DragEvents } from './tab-drag.ts';
import { focusTarget, TabStop } from './tab-keys.ts';
import {
  arrange,
  isGroup,
  leaverOf,
  near,
  shownTabs,
  unfold,
  without,
  type Item,
  type Leaver,
} from './tab-order.ts';
import { TabOverflow } from './tab-overflow.ts';
import { pointOf, TabView, tabTitle } from './tab-view.ts';

/** So many tabs or groups on each side of the visible one are enough to fill a window. */
const FIRST_TABS = 60;
/** More than that glide only when the user moves them. */
const MAX_GLIDING = 200;

/**
 * The row or list of tabs. Arrow keys move the focus, or the tab together with Ctrl and Shift. Enter
 * switches, Delete closes. Groups only fold when the tabs would not fit otherwise.
 */
export class TabBar {
  readonly #list = byId('tabs', HTMLElement);
  readonly #tabStop = new TabStop(this.#list, () => this.#activeButton());
  readonly #views = new Map<TabId, TabView>();
  readonly #groups = new Map<GroupName, GroupView>();
  readonly #status = byId('tab-status', HTMLElement);
  readonly #send: SendCommand;
  readonly #drag: TabDrag;
  readonly #dropMark: DropMark;
  readonly #hold: BarHold;
  readonly #room: BarRoom;
  readonly #overflow: TabOverflow;
  #open: ReadonlySet<GroupName> = new Set();
  /** So many tabs were there when the bar last chose the open groups. */
  #count = 0;
  #active: TabId | null = null;
  #latest: BrowserState | null = null;
  /** Stays until the browser has arranged the tabs without it. */
  #leaver: Leaver | null = null;
  #placement: TabPlacement | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    const row = byId('tab-row', HTMLElement);
    this.#drag = new TabDrag(row, this.#list, this.#dragEvents());
    byId('new-tab', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'newTab' });
    });
    this.#dropMark = new DropMark(this.#list, (before) => {
      const command = { type: 'take', before: before && this.#firstTabOf(before) } as const;
      send({ type: 'transfer', command });
    });
    new BarUse(row, this.#list, send);
    this.#hold = new BarHold(row, this.#list, () => {
      if (this.#latest) this.#settle(this.#latest);
    });
    this.#overflow = new TabOverflow(this.#list, send);
    this.#room = new BarRoom(row, this.#list, (isFirst) => {
      this.#fit(isFirst);
    });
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
      const target = focusTarget(this.#list, event.target, event);
      if (!target) return;
      event.preventDefault();
      target.focus();
    });
    this.#list.addEventListener(
      'wheel',
      (event) => {
        if (event.deltaX === 0) this.#list.scrollLeft += event.deltaY;
      },
      { passive: true },
    );
  }

  #dragEvents(): DragEvents {
    const send = this.#send;
    return {
      started: () => {
        send({ type: 'focusInterface' });
      },
      dropped: (tab, before) => {
        this.#move(tab, before);
      },
      canLeave: (tab) => this.#latest?.canTransferTabs === true && this.#groupOf(tab) === undefined,
      left: (tab) => {
        this.#showWithout(tab && this.#firstTabOf(tab));
      },
      movedOutside: (tab, pointer, { width, height }) => {
        const id = this.#firstTabOf(tab);
        if (id === null) return;
        send({ type: 'transfer', command: { type: 'drag', id, pointer, width, height } });
      },
      cameBack: () => {
        send({ type: 'transfer', command: { type: 'cancel' } });
      },
      droppedOutside: () => {
        send({ type: 'transfer', command: { type: 'drop' } });
      },
      ended: () => {
        if (this.#active !== null) send({ type: 'activateTab', id: this.#active });
      },
    };
  }

  render(state: BrowserState, event: UiEvent): void {
    this.#latest = state;
    const { tabs: placement } = state.appearance.layout;
    this.#drag.setVertical(placement !== 'top');
    if (event.type === 'tabActivated') this.#hold.noteSwitch();
    if (this.#overflow.isOpenedBy(event)) this.#hold.end();
    const open = this.#groupsToOpen(state);
    const opens = [...open].some((group) => !this.#open.has(group));
    const folds = [...this.#open].some((group) => !open.has(group));
    if (this.#hold.active && placement === 'top') this.#keepWidths(event, opens);
    this.#open = open;
    const isGone = !state.tabs.some(({ id }) => id === this.#leaver?.id);
    if (event.type === 'tabsArranged' && isGone) this.#leaver = null;
    const items = this.#itemsOf(state);
    const isMove = event.type === 'tabMoved' || event.type === 'tabsArranged';
    if (isMove || (this.#drag.active && ['tabOpened', 'tabClosed'].includes(event.type))) {
      this.#glide(state, event);
    } else if (this.#countNew(items) > 2 * FIRST_TABS) {
      this.#renderInSteps(state, items);
    } else if (this.#views.size > 0 && (opens || folds)) {
      this.#glide(state, event);
    } else {
      this.#renderTabs(state, items);
      this.#drag.redraw();
    }
    // The list of all tabs leads to one that is beyond the edge, even if it is the visible one.
    if (event.type === 'tabActivated') this.#revealUnlessBusy();
    if (event.type === 'tabMoved') this.#announce(state, event.id);
    if (event.type === 'tabIncoming') this.#dropMark.update(event.tab, placement !== 'top');
  }

  /** While the pointer is busy in the bar, all groups that were open before stay that way. */
  #groupsToOpen(state: BrowserState): ReadonlySet<GroupName> {
    const { lengths } = this.#room;
    const group = activeTab(state)?.group ?? null;
    if (this.#hold.active || !lengths)
      return new Set(group === null ? this.#open : [...this.#open, group]);
    const tabs = this.#tabsOf(state);
    const count = tabs.length;
    const isSteady = count === this.#count;
    this.#count = count;
    return groupsThatFit(arrange(tabs), lengths, { active: group, open: this.#open, isSteady });
  }

  #tabsOf({ tabs }: BrowserState): readonly Tab[] {
    return this.#leaver ? without(tabs, this.#leaver) : tabs;
  }

  #itemsOf(state: BrowserState): Item[] {
    return unfold(arrange(this.#tabsOf(state)), this.#open);
  }

  /** Shows the bar as it will be when the dragged tab is gone, or with all tabs again. */
  #showWithout(id: TabId | null): void {
    const state = this.#latest;
    if (!state) return;
    this.#hold.end();
    this.#leaver = id === null ? null : leaverOf(state.tabs, id);
    this.#open = this.#groupsToOpen(state);
    this.#renderTabs(state, this.#itemsOf(state));
  }

  /** The bar has become longer or shorter. */
  #fit(isFirst: boolean): void {
    const state = this.#latest;
    if (!state) return;
    this.#overflow.fit(this.#hold.active);
    if (this.#hold.active) return;
    const open = this.#groupsToOpen(state);
    const isSame =
      open.size === this.#open.size && [...open].every((group) => this.#open.has(group));
    if (isSame && !isFirst) this.#reveal(this.#activeButton());
    if (isSame) return;
    this.#open = open;
    const items = this.#itemsOf(state);
    if (this.#countNew(items) > 2 * FIRST_TABS) this.#renderInSteps(state, items);
    else if (isFirst) this.#renderTabs(state, items);
    else this.#settle(state);
  }

  #keepWidths(event: UiEvent, opens: boolean): void {
    if (event.type === 'tabClosed') this.#hold.keepAll();
    else if (event.type === 'tabOpened' || opens) this.#hold.keepBeforePointer();
  }

  /** The pointer has left the bar, which shows now what it would have shown without it. */
  #settle(state: BrowserState): void {
    this.#open = this.#groupsToOpen(state);
    const items = this.#itemsOf(state);
    this.#glideUnlessMany(() => {
      this.#renderTabs(state, items);
      if (!this.#drag.active) this.#reveal(this.#activeButton());
    });
  }

  #glide(state: BrowserState, event: UiEvent): void {
    const change = (): void => {
      if (this.#hasDropped(event)) this.#drag.finish();
      this.#renderTabs(state, this.#itemsOf(state));
      if (event.type === 'tabMoved') this.#reveal(this.#views.get(event.id)?.button);
    };
    if (this.#drag.active || event.type === 'tabMoved') this.#drag.glide(change);
    else this.#glideUnlessMany(change);
  }

  #glideUnlessMany(change: () => void): void {
    if (this.#views.size + this.#groups.size > MAX_GLIDING) change();
    else this.#drag.glide(change);
  }

  /** Whether the event tells the new place of the tab or group that the user dropped. */
  #hasDropped(event: UiEvent): boolean {
    if (event.type === 'tabMoved') {
      return this.#drag.isDropped(this.#views.get(event.id)?.element);
    }
    const groups = event.type === 'tabsArranged' ? [...this.#groups.values()] : [];
    return groups.some(({ element }) => this.#drag.isDropped(element));
  }

  #countNew(items: Item[]): number {
    const tabs = shownTabs(items).filter(({ id }) => !this.#views.has(id));
    const groups = items.filter(isGroup).filter(({ name }) => !this.#groups.has(name));
    return tabs.length + groups.length;
  }

  /** Shows the tabs that fit into the window before it adds the others. */
  #renderInSteps(state: BrowserState, items: Item[]): void {
    this.#renderTabs(state, near(items, state.activeTab, FIRST_TABS));
    requestAnimationFrame(() => {
      setTimeout(() => {
        // An event may have added them already.
        if (this.#latest === state) this.#renderTabs(state, this.#itemsOf(state));
        if (!this.#hold.active) this.#reveal(this.#activeButton());
      });
    });
  }

  #renderTabs(state: BrowserState, items: Item[]): void {
    const focusedIndex = this.#tabStop.focusedIndex();
    this.#removeGone(state, items);
    items.forEach((item, index) => {
      if (!isGroup(item)) {
        this.#renderTab(item, this.#list, index, state.activeTab);
        return;
      }
      const group = this.#groups.get(item.name) ?? this.#addGroup(item.name);
      this.#place(group.element, this.#list, index);
      group.render(item);
      item.tabs.forEach((tab, place) => {
        this.#renderTab(tab, group.element, place + 1, state.activeTab);
      });
    });
    const { tabs: placement } = state.appearance.layout;
    setAttribute(this.#list, 'aria-orientation', placement === 'top' ? 'horizontal' : 'vertical');
    const switched = this.#active !== state.activeTab || this.#placement !== placement;
    this.#placement = placement;
    this.#active = state.activeTab;
    const button = this.#activeButton();
    const isShorter = this.#overflow.render(items, this.#tabsOf(state).length, this.#hold.active);
    if (switched || isShorter) this.#revealUnlessBusy();
    if (focusedIndex >= 0 && this.#tabStop.focusedIndex() < 0)
      this.#tabStop.focusNear(focusedIndex);
    if (this.#tabStop.focusedIndex() < 0) this.#tabStop.set(button);
  }

  #renderTab(tab: Tab, parent: HTMLElement, index: number, active: TabId | null): void {
    const view = this.#views.get(tab.id) ?? this.#addTab(tab);
    this.#place(view.element, parent, index);
    view.render(tab, tab.id === active);
  }

  #place(part: HTMLElement, parent: HTMLElement, index: number): void {
    const place = parent.children[index] ?? null;
    if (place === part) return;
    // Unlike inserting it again, a move keeps the focus and running animations.
    if (part.isConnected) parent.moveBefore(part, place);
    else parent.insertBefore(part, place);
  }

  #reveal(button: HTMLButtonElement | undefined): void {
    button?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
  }

  /** The bar stays still while the pointer is busy in it. */
  #revealUnlessBusy(): void {
    if (!this.#drag.active && !this.#hold.active) this.#reveal(this.#activeButton());
  }

  #announce({ tabs }: BrowserState, id: TabId): void {
    const index = tabs.findIndex((tab) => tab.id === id);
    const tab = tabs[index];
    if (tab) setText(this.#status, texts().tabMoved(tabTitle(tab), index + 1, tabs.length));
  }

  /** Returns whether the key moves a tab or group, even if it is already at the end. */
  #moveWithKey(event: KeyboardEvent): boolean {
    if (!event.ctrlKey || !event.shiftKey || event.altKey || event.metaKey) return false;
    const top = this.#placement === 'top';
    const isBack = event.key === (top ? 'ArrowLeft' : 'ArrowUp');
    if (!isBack && event.key !== (top ? 'ArrowRight' : 'ArrowDown')) return false;
    const focused = document.activeElement?.closest('.meow-tab');
    const movable = focused && movableOf(focused);
    if (!movable) return true;
    const neighbours = neighboursOf(movable);
    const index = neighbours.indexOf(movable);
    const last = neighbours.length - 1;
    if (isBack && index > 0) this.#move(movable, neighbours[index - 1] ?? null);
    if (!isBack && index < last) this.#move(movable, neighbours[index + 2] ?? null);
    return true;
  }

  #move(movable: Element, before: Element | null): void {
    const target = before && this.#firstTabOf(before);
    const name = this.#groupOf(movable);
    if (name !== undefined) {
      this.#send({ type: 'moveGroup', name, before: target });
      return;
    }
    const id = this.#firstTabOf(movable);
    if (id !== null) this.#send({ type: 'moveTab', id, before: target });
  }

  #groupOf(element: Element): GroupName | undefined {
    return [...this.#groups.values()].find((view) => view.element === element)?.name;
  }

  #firstTabOf(element: Element): TabId | null {
    const name = this.#groupOf(element);
    if (name !== undefined)
      return this.#latest?.tabs.find(({ group }) => group === name)?.id ?? null;
    return [...this.#views.values()].find((view) => view.element === element)?.id ?? null;
  }

  #addTab(tab: Tab): TabView {
    const view = new TabView(tab, this.#send);
    this.#views.set(tab.id, view);
    return view;
  }

  #addGroup(name: GroupName): GroupView {
    const view = new GroupView(name, this.#send);
    this.#groups.set(name, view);
    return view;
  }

  #removeGone(state: BrowserState, items: Item[]): void {
    const tabs = new Set(shownTabs(items).map(({ id }) => id));
    // It may come back.
    const leaver = state.tabs.find(({ id }) => id === this.#leaver?.id);
    if (leaver) tabs.add(leaver.id);
    for (const [id, view] of this.#views) {
      if (tabs.has(id)) continue;
      view.element.remove();
      this.#views.delete(id);
    }
    const groups = new Set(items.filter(isGroup).map(({ name }) => name));
    for (const [name, { element }] of this.#groups) {
      if (groups.has(name)) continue;
      // The tabs that are left stay where they were.
      for (const tab of element.querySelectorAll('.meow-tab:not(.meow-group-head)'))
        this.#list.moveBefore(tab, element);
      element.remove();
      this.#groups.delete(name);
    }
  }

  #activeButton(): HTMLButtonElement | undefined {
    return this.#active === null ? undefined : this.#views.get(this.#active)?.button;
  }
}
