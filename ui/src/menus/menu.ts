import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost, type SendCommand } from '../host.ts';
import { applyLanguage } from '../language.ts';
import type { UiCommand, UiEvent } from '../protocol.ts';
import { entryAfter } from './menu-keys.ts';

/** The page of a menu, which opens above the website. The browser closes it when it loses the focus. */
export class Menu {
  readonly #element = byId('menu', HTMLElement);
  readonly #send: SendCommand;

  constructor(receive: (event: UiEvent) => void) {
    this.#element.addEventListener('keydown', (event) => {
      this.#moveFocus(event);
    });
    this.#send = connectHost((event) => {
      if (event.type === 'snapshot') {
        applyAppearance(event.state.appearance);
        applyLanguage(event.state.appearance.language);
      }
      receive(event);
    });
    this.#send({ type: 'ready' });
  }

  /** Replaces the content and focuses the chosen entry, or else the first one. */
  show(...content: Element[]): void {
    this.#element.replaceChildren(...content);
    this.#element.hidden = false;
    const chosen = this.#element.querySelector<HTMLElement>('[aria-checked="true"]');
    (chosen ?? this.#element.querySelector('button'))?.focus();
  }

  /** The browser closes the menu with the command. */
  createEntry(command: UiCommand, ...content: (Element | string)[]): HTMLButtonElement {
    const entry = document.createElement('button');
    entry.type = 'button';
    entry.role = 'menuitem';
    entry.tabIndex = -1;
    entry.append(...content);
    entry.addEventListener('click', () => {
      this.#send(command);
    });
    return entry;
  }

  #moveFocus(event: KeyboardEvent): void {
    const entries = [...this.#element.querySelectorAll('button')];
    const current = entries.findIndex((entry) => entry === document.activeElement);
    const names = entries.map((entry) => entry.textContent);
    const isPlain = !event.ctrlKey && !event.altKey && !event.metaKey;
    const next = isPlain ? entryAfter(event.key, current, names) : null;
    if (next === null) return;
    event.preventDefault();
    entries[next]?.focus();
  }
}
