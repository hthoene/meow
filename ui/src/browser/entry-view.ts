import { setAttribute, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import { onMenuClick } from './anchor.ts';
import { SiteIcon } from './site-icon.ts';
import type { Entry } from './tab-order.ts';

/** An entry in the tab bar for several tabs of a website. A click lists them. */
export class EntryView {
  readonly element = document.createElement('div');
  readonly #button = document.createElement('button');
  readonly #icon = new SiteIcon();
  readonly #name = document.createElement('span');
  readonly #count = document.createElement('span');

  constructor(name: string, send: SendCommand) {
    this.element.className = 'meow-tab';
    this.element.role = 'presentation';
    this.element.toggleAttribute('data-gathered', true);
    this.#name.className = 'meow-tab-title';
    this.#name.textContent = name;
    this.#count.className = 'meow-tab-count';
    this.#button.type = 'button';
    this.#button.tabIndex = -1;
    this.#button.role = 'tab';
    this.#button.ariaSelected = 'false';
    this.#button.ariaHasPopup = 'menu';
    this.#button.append(this.#icon.element, this.#name, this.#count);
    this.element.append(this.#button);
    onMenuClick(this.#button, (anchor) => {
      send({ type: 'openTabMenu', topic: { type: 'gathered', name }, anchor });
    });
  }

  render({ name, icon, count }: Entry): void {
    setText(this.#count, String(count));
    const label = texts().gatheredTabs(name, count);
    setAttribute(this.#button, 'aria-label', label);
    setAttribute(this.#button, 'title', label);
    this.#icon.render(icon, 'globe');
  }
}
