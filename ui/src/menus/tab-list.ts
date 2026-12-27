import { applyEvent } from '../browser/state.ts';
import { symbolOf, tabTitle } from '../browser/tab-view.ts';
import { byId, setText } from '../dom.ts';
import type { BrowserState, Tab, TabId } from '../protocol.ts';
import { SiteIcon } from '../site-icon.ts';
import { Menu } from './menu.ts';

/** A tab in the list, which can change while the list is open. */
class Entry {
  readonly element: HTMLButtonElement;
  readonly #icon = new SiteIcon();
  readonly #title = document.createElement('span');

  constructor(id: TabId) {
    this.element = menu.createEntry({ type: 'activateTab', id }, this.#icon.element, this.#title);
    this.element.className = 'meow-step';
  }

  render(tab: Tab, isActive: boolean): void {
    this.#icon.render(tab.icon, symbolOf(tab.url));
    setText(this.#title, tabTitle(tab));
    this.element.title = tabTitle(tab);
    this.element.ariaCurrent = isActive ? 'true' : null;
  }
}

const entries = new Map<TabId, Entry>();
let state: BrowserState | null = null;
const menu = new Menu((event) => {
  const previous = state;
  if (event.type === 'snapshot') state = event.state;
  else if (state) state = applyEvent(state, event);
  if (!state || (state.tabs === previous?.tabs && state.activeTab === previous.activeTab)) return;
  show(state);
  if (!previous) document.querySelector('[aria-current]')?.scrollIntoView({ block: 'center' });
});

function show({ tabs, activeTab }: BrowserState): void {
  const shown = tabs.map((tab) => {
    const entry = entries.get(tab.id) ?? new Entry(tab.id);
    entries.set(tab.id, entry);
    entry.render(tab, tab.id === activeTab);
    return entry.element;
  });
  const element = byId('menu', HTMLElement);
  const isSame =
    shown.length === element.childElementCount &&
    shown.every((entry, index) => entry === element.children[index]);
  if (isSame) return;
  const { activeElement } = document;
  const { scrollTop } = element;
  menu.showContext(...shown);
  element.scrollTop = scrollTop;
  if (activeElement instanceof HTMLButtonElement) activeElement.focus({ preventScroll: true });
}
