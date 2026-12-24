import { setAttribute, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { GroupName } from '../protocol.ts';
import { SiteIcon } from '../site-icon.ts';
import type { Group } from './tab-order.ts';
import { countSigned, describeSigns, TabSigns } from './tab-signs.ts';

/** The tabs of a website behind a head with its icon. While the group is folded, only the head is there. */
export class GroupView {
  readonly name: GroupName;
  readonly element = document.createElement('div');
  readonly #button = document.createElement('button');
  readonly #icon = new SiteIcon();
  readonly #name = document.createElement('span');
  readonly #count = document.createElement('span');
  readonly #signs: TabSigns;

  constructor(name: GroupName, send: SendCommand) {
    this.name = name;
    this.element.className = 'meow-group';
    this.element.role = 'presentation';
    const head = document.createElement('div');
    head.className = 'meow-tab meow-group-head';
    head.role = 'presentation';
    this.#name.className = 'meow-tab-title meow-label';
    this.#name.textContent = name;
    this.#count.className = 'meow-tab-count meow-label';
    this.#button.type = 'button';
    this.#button.tabIndex = -1;
    this.#button.role = 'tab';
    this.#button.ariaSelected = 'false';
    this.#button.append(this.#icon.element, this.#name, this.#count);
    this.#button.addEventListener('click', () => {
      if (!this.element.querySelector('[aria-selected="true"]')) {
        send({ type: 'activateGroup', name });
      }
    });
    head.append(this.#button);
    this.#signs = new TabSigns(head, this.#name, send);
    this.element.append(head);
  }

  render({ name, icon, members, tabs }: Group): void {
    const isFolded = tabs.length === 0;
    this.element.toggleAttribute('data-folded', isFolded);
    this.element.style.setProperty('--shown', String(tabs.length));
    this.element.style.setProperty('--signed', String(countSigned(tabs)));
    setText(this.#count, String(members.length));
    // In an open group, the tabs have their own signs.
    const signing = isFolded ? members : [];
    const signs = describeSigns(signing);
    const label = texts().tabGroup(name, members.length);
    setAttribute(this.#button, 'aria-label', label);
    setAttribute(this.#button, 'title', signs ? `${label}\n${signs}` : label);
    setAttribute(this.#button, 'aria-description', signs);
    setAttribute(this.#button, 'aria-expanded', String(!isFolded));
    this.#icon.render(icon, 'globe');
    this.#signs.render(signing);
  }
}
