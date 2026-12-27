import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost, type SendCommand } from '../host.ts';
import { applyLanguage } from '../language.ts';
import type { Appearance, UiCommand, UiEvent } from '../protocol.ts';
import { entryAfter } from './menu-keys.ts';

/** The page of a menu, which opens above the website. The browser closes it when it loses the focus. */
export class Menu {
  readonly #element = byId('menu', HTMLElement);
  readonly send: SendCommand;

  /** The answer to the first command has to contain the appearance. */
  constructor(receive: (event: UiEvent) => void, first: UiCommand = { type: 'ready' }) {
    this.#element.tabIndex = -1;
    this.#element.addEventListener('keydown', (event) => {
      this.#moveFocus(event);
    });
    this.send = connectHost((event) => {
      if (event.type === 'snapshot') this.#adapt(event.state.appearance);
      if (event.type === 'tabMenu' || event.type === 'bookmarkMenu') {
        this.#adapt(event.menu.appearance);
      }
      if (event.type === 'pageSteps') this.#adapt(event.steps.appearance);
      receive(event);
    });
    this.send(first);
  }

  /** Replaces the content and focuses the chosen entry, or else the first one. */
  show(...content: Element[]): void {
    this.showContext(...content);
    const chosen = this.#element.querySelector<HTMLElement>('[aria-checked="true"]');
    (chosen ?? this.#element.querySelector('button'))?.focus();
  }

  /** Like `show` for a menu at the pointer, where no entry stands out until the first arrow key. */
  showContext(...content: Element[]): void {
    this.#element.replaceChildren(...content);
    this.#element.hidden = false;
    this.#element.scrollTop = 0;
    this.#element.focus();
  }

  /** Makes room for something else in the same window. */
  hide(): void {
    this.#element.hidden = true;
  }

  /**
   * The browser closes the menu with the command. Instead, an entry can do something in the menu. Without
   * either, it is there but disabled.
   */
  createEntry(
    command: UiCommand | (() => void) | false,
    ...content: (Element | string)[]
  ): HTMLButtonElement {
    const entry = document.createElement('button');
    entry.type = 'button';
    entry.role = 'menuitem';
    entry.tabIndex = -1;
    entry.append(...content);
    if (command === false) entry.ariaDisabled = 'true';
    entry.addEventListener('click', () => {
      if (typeof command === 'function') command();
      else if (command) this.send(command);
    });
    return entry;
  }

  /** In a row, the other two arrow keys move the focus as well. */
  #keyInColumn(key: string): string {
    if (this.#element.ariaOrientation !== 'horizontal') return key;
    return { ArrowLeft: 'ArrowUp', ArrowRight: 'ArrowDown' }[key] ?? key;
  }

  #adapt(appearance: Appearance): void {
    applyAppearance(appearance);
    applyLanguage(appearance.language);
  }

  #moveFocus(event: KeyboardEvent): void {
    // What stands beside an entry is not one of its own.
    const entries = [...this.#element.querySelectorAll<HTMLElement>('button:not([data-beside])')];
    const focused = entries.findIndex((entry) => entry === document.activeElement);
    // Without a focused entry, the keys start from the one that is marked.
    const current =
      focused >= 0 ? focused : entries.findIndex(({ ariaCurrent }) => ariaCurrent === 'true');
    const names = entries.map((entry) => entry.textContent);
    const isPlain = !event.ctrlKey && !event.altKey && !event.metaKey;
    const next = isPlain ? entryAfter(this.#keyInColumn(event.key), current, names) : null;
    if (next === null) return;
    event.preventDefault();
    entries[next]?.focus();
  }
}
