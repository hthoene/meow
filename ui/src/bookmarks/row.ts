import { createIcon, setAttribute, setLabel, setText } from '../dom.ts';
import { texts } from '../language.ts';
import type { BookmarkId } from '../protocol.ts';
import { SiteIcon } from '../site-icon.ts';
import { nameOf, type BookmarkTree, type Row } from './tree.ts';

/** What the buttons beside a name do. */
export type RowAction = 'edit' | 'remove';

const SYMBOLS = { edit: 'edit', remove: 'close' } as const satisfies Record<RowAction, string>;

/** A bookmark or folder in a menu. */
export class BookmarkRow {
  readonly element = document.createElement('li');
  readonly button = document.createElement('button');
  readonly #icon = new SiteIcon();
  readonly #name = document.createElement('span');
  readonly #count = document.createElement('span');
  readonly #chevron = createIcon('chevron');
  readonly #actions = {
    edit: createAction('edit'),
    remove: createAction('remove'),
  };

  constructor(id: BookmarkId) {
    this.element.className = 'meow-bookmark-row';
    this.element.dataset['id'] = String(id);
    this.button.type = 'button';
    this.button.className = 'meow-bookmark';
    this.#name.className = 'meow-bookmark-name';
    this.#count.className = 'meow-bookmark-count';
    this.#chevron.classList.add('meow-bookmark-chevron');
    this.button.append(this.#icon.element, this.#name);
    this.element.append(this.button, ...Object.values(this.#actions));
  }

  show({ entry, depth, isOpen }: Row, tree: BookmarkTree, isCurrent: boolean): void {
    const isFolder = entry.content.type === 'folder';
    const name = nameOf(entry);
    this.element.style.setProperty('--depth', String(depth));
    this.element.toggleAttribute('data-folder', isFolder);
    this.#icon.render(tree.iconOf(entry), isFolder ? 'folder' : 'globe');
    setText(this.#name, name);
    if (entry.content.type === 'page') {
      setAttribute(this.button, 'title', `${name}\n${entry.content.url}`);
    } else {
      setAttribute(this.button, 'title', name);
      setAttribute(this.button, 'aria-expanded', String(isOpen));
      setText(this.#count, String(tree.childrenOf(entry.id).length));
      if (!this.#count.isConnected) this.button.append(this.#count, this.#chevron);
    }
    const { edit, remove } = this.#actions;
    setLabel(edit, texts().edit);
    setLabel(remove, texts().remove);
    setAttribute(edit, 'aria-label', texts().editBookmark(name));
    setAttribute(remove, 'aria-label', texts().removeBookmark(name));
    // The Tab key stops at one row, and the arrow keys lead to the others.
    for (const button of [this.button, edit, remove]) button.tabIndex = isCurrent ? 0 : -1;
  }

  /** Shows something else in the place of the bookmark, or the bookmark again. */
  embed(content: HTMLElement | null): void {
    const parts = content ? [content] : [this.button, ...Object.values(this.#actions)];
    if (this.element.firstElementChild !== parts[0]) this.element.replaceChildren(...parts);
  }
}

function createAction(action: RowAction): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'meow-panel-action';
  button.dataset['action'] = action;
  button.append(createIcon(SYMBOLS[action]));
  return button;
}
