import { entryAfter } from '../menus/menu-keys.ts';
import type { Bookmark, BookmarkId, BookmarkList } from '../protocol.ts';
import { BookmarkDrag, idOf } from './drag.ts';
import { canMove, dropOn, placeBeside, type Place } from './drop.ts';
import { BookmarkRow, type RowAction } from './row.ts';
import { BookmarkTree, nameOf, type Row } from './tree.ts';

/** The list only contains the rows around the visible ones, because there can be thousands. */
const RENDERED = 40;
const RENDERED_BEFORE = 10;

export interface ListEvents {
  open: (id: BookmarkId, newTab: boolean) => void;
  act: (id: BookmarkId, action: RowAction) => void;
  move: (id: BookmarkId, place: Place) => void;
}

/** Bookmarks one below the other. Folders open inside the list. */
export class BookmarkListView {
  readonly #element: HTMLElement;
  readonly #events: ListEvents;
  readonly #drag: BookmarkDrag;
  readonly #open = new Set<BookmarkId>();
  readonly #views = new Map<BookmarkId, BookmarkRow>();
  #tree = new BookmarkTree({ entries: [], icons: [] });
  #entries: Bookmark[] = [];
  #rows: Row[] = [];
  /** The row the keyboard is at. */
  #current = 0;
  #embedded: { id: BookmarkId; content: HTMLElement } | null = null;
  #first = 0;

  /** Keys work everywhere in the menu, so that the first one leads into the list. */
  constructor(element: HTMLElement, menu: HTMLElement, events: ListEvents) {
    this.#element = element;
    this.#events = events;
    this.#drag = new BookmarkDrag(element, true, {
      dropOn: (dragged, target, part) => {
        const drop = dropOn(this.#rows, this.#indexOf(target), part);
        return drop && canMove(this.#tree, dragged, drop.place) ? drop : null;
      },
      move: events.move,
      rest: (folder) => {
        this.#setOpen(folder, true);
      },
    });
    element.addEventListener('scroll', () => {
      if (this.#firstVisible() !== this.#first) this.#render();
    });
    element.addEventListener('focusin', ({ target }) => {
      const row = this.#rowOf(target);
      if (row) this.#setCurrent(this.#indexOf(idOf(row)));
    });
    element.addEventListener('click', (event) => {
      this.#click(event);
    });
    element.addEventListener('auxclick', (event) => {
      if (event.button === 1) this.#click(event);
    });
    // Otherwise the middle button would start to scroll.
    element.addEventListener('mousedown', (event) => {
      if (event.button === 1) event.preventDefault();
    });
    menu.addEventListener('keydown', (event) => {
      if (!this.#embedded?.content.contains(event.target as Node)) this.#press(event);
    });
  }

  get tree(): BookmarkTree {
    return this.#tree;
  }

  /** Shows the top level, a folder, or the end of one, depending on the entries. */
  show(list: BookmarkList, entriesOf: (tree: BookmarkTree) => Bookmark[]): void {
    this.#tree = new BookmarkTree(list);
    this.#entries = entriesOf(this.#tree);
    this.#update();
  }

  /** Shows something in the place of an entry, whose folders open for it. */
  embed(id: BookmarkId, content: HTMLElement): void {
    this.#embedded = { id, content };
    this.reveal(id);
  }

  /** Shows the entry again and moves the focus to it. */
  release(): void {
    const id = this.#embedded?.id;
    this.#embedded = null;
    this.#render();
    if (id !== undefined && this.#tree.get(id)) this.#focus(this.#indexOf(id));
  }

  reveal(id: BookmarkId): void {
    for (const folder of this.#tree.foldersOf(id)) this.#open.add(folder.id);
    this.#update();
    this.#setCurrent(this.#indexOf(id));
    this.#views.get(id)?.element.scrollIntoView({ block: 'nearest' });
  }

  #update(): void {
    const id = this.#rows[this.#current]?.entry.id;
    this.#rows = this.#tree.rows(this.#entries, this.#open);
    const index = id === undefined ? -1 : this.#indexOf(id);
    const last = Math.max(this.#rows.length - 1, 0);
    this.#current = index < 0 ? Math.min(this.#current, last) : index;
    this.#render();
  }

  #render(): void {
    const hadFocus = this.#element.contains(document.activeElement);
    this.#first = this.#firstVisible();
    const indices = this.#renderedIndices();
    const ids = new Set(indices.map((index) => this.#rows[index]?.entry.id));
    for (const [id, view] of this.#views) {
      if (ids.has(id)) continue;
      view.element.remove();
      this.#views.delete(id);
    }
    let end = 0;
    let place = this.#element.firstElementChild;
    for (const index of indices) {
      const view = this.#showRow(index);
      if (!view) continue;
      view.element.style.setProperty('--gap', String(index - end));
      end = index + 1;
      if (view.element === place) place = place.nextElementSibling;
      // Moving keeps the focus and what is selected.
      else if (view.element.isConnected) this.#element.moveBefore(view.element, place);
      else this.#element.insertBefore(view.element, place);
    }
    this.#element.style.setProperty('--rest', String(this.#rows.length - end));
    const isScrolling = this.#element.scrollHeight > this.#element.clientHeight;
    this.#element.toggleAttribute('data-scrolls', isScrolling);
    if (hadFocus && !this.#element.contains(document.activeElement)) this.#focus(this.#current);
    this.#drag.redraw();
  }

  /** The rows around the visible ones, and those that have to stay for the keyboard and a form. */
  #renderedIndices(): number[] {
    const end = Math.min(this.#first + RENDERED, this.#rows.length);
    const indices = new Set<number>();
    for (let index = this.#first; index < end; index += 1) indices.add(index);
    if (this.#current < this.#rows.length) indices.add(this.#current);
    const embedded = this.#embedded ? this.#indexOf(this.#embedded.id) : -1;
    if (embedded >= 0) indices.add(embedded);
    return [...indices].sort((left, right) => left - right);
  }

  #showRow(index: number): BookmarkRow | undefined {
    const row = this.#rows[index];
    if (!row) return undefined;
    const { id } = row.entry;
    const view = this.#views.get(id) ?? new BookmarkRow(id);
    this.#views.set(id, view);
    view.show(row, this.#tree, index === this.#current);
    view.embed(this.#embedded?.id === id ? this.#embedded.content : null);
    return view;
  }

  #firstVisible(): number {
    const first = Math.floor(this.#element.scrollTop / this.#rowSize()) - RENDERED_BEFORE;
    return Math.max(0, Math.min(first, this.#rows.length - RENDERED));
  }

  /** Every row has the same size, except for a form. It is lower than the rows in reserve. */
  #rowSize(): number {
    const button = this.#element.querySelector<HTMLElement>('.meow-bookmark');
    return Math.max(button?.offsetHeight ?? 0, 1);
  }

  #indexOf(id: BookmarkId): number {
    return this.#rows.findIndex(({ entry }) => entry.id === id);
  }

  #rowOf(target: EventTarget | null): HTMLElement | null {
    return target instanceof Element ? target.closest<HTMLElement>('[data-id]') : null;
  }

  #setCurrent(index: number): void {
    if (index < 0 || index === this.#current) return;
    this.#current = index;
    this.#render();
  }

  #focus(index: number): void {
    this.#setCurrent(index);
    const id = this.#rows[index]?.entry.id;
    const view = id === undefined ? undefined : this.#views.get(id);
    view?.button.focus({ preventScroll: true });
    view?.element.scrollIntoView({ block: 'nearest' });
  }

  #setOpen(id: BookmarkId, isOpen: boolean): void {
    if (isOpen) this.#open.add(id);
    else this.#open.delete(id);
    this.#update();
  }

  #click(event: MouseEvent): void {
    const { target } = event;
    const item = this.#rowOf(target);
    if (!item || !(target instanceof Element) || !target.closest('.meow-bookmark-row > button'))
      return;
    const id = idOf(item);
    const action = target.closest<HTMLElement>('[data-action]')?.dataset['action'];
    if (action === 'edit' || action === 'remove') {
      if (event.button === 0) this.#events.act(id, action);
      return;
    }
    this.#choose(id, event.button === 1 || event.ctrlKey || event.metaKey);
  }

  #choose(id: BookmarkId, newTab: boolean): void {
    const row = this.#rows[this.#indexOf(id)];
    if (row?.entry.content.type === 'folder') this.#setOpen(id, !row.isOpen);
    else if (row) this.#events.open(id, newTab);
  }

  #press(event: KeyboardEvent): void {
    const isInside = this.#element.contains(document.activeElement);
    const row = isInside ? this.#rows[this.#current] : undefined;
    if (row && this.#pressOnRow(event, row)) {
      event.preventDefault();
      return;
    }
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const names = this.#rows.map(({ entry }) => nameOf(entry));
    const next = entryAfter(event.key, row ? this.#current : -1, names);
    if (next === null || !this.#rows[next]) return;
    event.preventDefault();
    this.#focus(next);
  }

  /** Returns whether the key does something with the row. */
  #pressOnRow(event: KeyboardEvent, { entry, isOpen }: Row): boolean {
    const { id, folder } = entry;
    if (event.altKey && (event.key === 'ArrowUp' || event.key === 'ArrowDown')) {
      const siblings = this.#tree.childrenOf(folder);
      const place = placeBeside(siblings, id, event.key === 'ArrowUp' ? -1 : 1);
      if (place) this.#events.move(id, place);
      return true;
    }
    if (event.altKey) return false;
    const isFolder = entry.content.type === 'folder';
    switch (event.key) {
      case 'Enter':
        if (!event.ctrlKey && !event.metaKey) return false;
        this.#choose(id, true);
        return true;
      case 'F2':
        this.#events.act(id, 'edit');
        return true;
      case 'Delete':
        this.#events.act(id, 'remove');
        return true;
      case 'ArrowRight':
        if (isFolder && !isOpen) this.#setOpen(id, true);
        else if (isFolder) this.#focus(Math.min(this.#current + 1, this.#rows.length - 1));
        return true;
      case 'ArrowLeft':
        if (isOpen) this.#setOpen(id, false);
        else if (folder !== null && this.#indexOf(folder) >= 0) this.#focus(this.#indexOf(folder));
        return true;
      default:
        return false;
    }
  }
}
