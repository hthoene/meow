import { createIcon, setAttribute, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { Texts } from '../languages/en.ts';
import type { Anchor, Tab, TabId } from '../protocol.ts';

/** What a tab is called, also while its page has no title. */
export function tabTitle({ title, url }: Tab): string {
  return title || url || texts().newTab;
}

/** The symbol of a tab whose website has no icon. */
function symbolOf(url: string): string {
  if (url.startsWith('meow://warning/')) return 'warning';
  if (url.startsWith('meow://settings/')) return 'settings';
  return url.startsWith('meow:') ? 'puzzle' : 'globe';
}

/** Where a menu opens, which is the middle of the tab if a key asked for it. */
export function pointOf({ clientX, clientY }: MouseEvent): Anchor {
  return { button: { x: clientX, y: clientY, width: 0, height: 0 }, pressedAt: null };
}

/** One tab in the tab bar with its close button. */
export class TabView {
  readonly id: TabId;
  readonly element = document.createElement('div');
  readonly button = document.createElement('button');
  readonly #title = document.createElement('span');
  readonly #icon = document.createElement('span');
  readonly #close = document.createElement('button');
  #iconSource = '';
  #shown: { tab: Tab; active: boolean; language: Texts } | null = null;

  constructor(tab: Tab, send: SendCommand) {
    const { id } = tab;
    this.id = id;
    this.element.className = 'meow-tab';
    this.element.role = 'presentation';
    this.#icon.className = 'meow-tab-icon';
    this.#title.className = 'meow-tab-title';
    this.button.type = 'button';
    this.button.tabIndex = -1;
    this.button.role = 'tab';
    this.button.append(this.#icon, this.#title);
    this.#close.type = 'button';
    this.#close.className = 'meow-tab-close';
    this.#close.tabIndex = -1;
    this.#close.append(createIcon('close'));
    this.element.append(this.button, this.#close);

    this.button.addEventListener('pointerdown', (event) => {
      if (event.button === 0) send({ type: 'activateTab', id });
    });
    this.button.addEventListener('click', (event) => {
      if (event.detail === 0) send({ type: 'activateTab', id });
    });
    this.#close.addEventListener('click', () => {
      send({ type: 'closeTab', id });
    });
    this.element.addEventListener('auxclick', (event) => {
      if (event.button === 1) send({ type: 'closeTab', id });
    });
    this.element.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      event.stopPropagation();
      send({ type: 'openTabMenu', topic: { type: 'tab', id }, anchor: pointOf(event) });
    });
    this.button.addEventListener('keydown', (event) => {
      if (event.key === 'Delete') send({ type: 'closeTab', id });
    });
  }

  render(tab: Tab, active: boolean): void {
    const language = texts();
    const last = this.#shown;
    // There can be a thousand tabs, of which mostly one changes.
    if (last?.tab === tab && last.active === active && last.language === language) return;
    this.#shown = { tab, active, language };
    const title = tabTitle(tab);
    setText(this.#title, title);
    setAttribute(this.button, 'title', title);
    setAttribute(this.button, 'aria-selected', String(active));
    setAttribute(this.button, 'aria-busy', String(tab.loading));
    this.#showPin(tab.pinned);
    setLabel(this.#close, language.closeTab(title));
    this.#renderIcon(tab.icon, symbolOf(tab.url));
  }

  /** Pinned tabs have a pin instead of the close button. */
  #showPin(pinned: boolean): void {
    if (this.#close.hidden === pinned) return;
    this.element.toggleAttribute('data-pinned', pinned);
    this.#close.hidden = pinned;
    if (!pinned) {
      this.#close.nextElementSibling?.remove();
      return;
    }
    const pin = createIcon('pin');
    pin.classList.add('meow-tab-pin');
    this.element.append(pin);
  }

  /** Shows the site icon, or a symbol while there is none. */
  #renderIcon(address: string | null, symbol: string): void {
    const source = address ?? symbol;
    if (source === this.#iconSource) return;
    this.#iconSource = source;
    if (address === null) {
      this.#icon.replaceChildren(createIcon(symbol));
      return;
    }
    const image = new Image();
    image.alt = '';
    // Otherwise the image would be dragged instead of the tab.
    image.draggable = false;
    image.src = address;
    image.addEventListener('error', () => {
      image.replaceWith(createIcon(symbol));
    });
    this.#icon.replaceChildren(image);
  }
}
