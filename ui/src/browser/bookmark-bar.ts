import { BookmarkDrag, idOf } from '../bookmarks/drag.ts';
import { canMove, dropOn, type Drop } from '../bookmarks/drop.ts';
import { BookmarkTree, nameOf } from '../bookmarks/tree.ts';
import { byId, setAttribute, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type {
  Anchor,
  Bookmark,
  BookmarkBar as Bar,
  BookmarkCommand,
  BookmarkId,
  BookmarkMenuTopic,
  BrowserState,
  UiEvent,
} from '../protocol.ts';
import { SiteIcon } from '../site-icon.ts';
import { onMenuClick } from './anchor.ts';
import { pointOf } from './tab-view.ts';

/** An optional row with the bookmarks and folders of the top level. */
export class BookmarkBar {
  readonly #element = byId('bookmark-bar', HTMLElement);
  readonly #items = byId('bookmark-items', HTMLElement);
  readonly #more = byId('more-bookmarks', HTMLButtonElement);
  readonly #send: SendCommand;
  #bar: Bar | null = null;
  #tree = new BookmarkTree({ entries: [], icons: [] });
  /** Whose menu is open. */
  #topic: BookmarkMenuTopic | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    new BookmarkDrag(this.#items, false, {
      dropOn: (dragged, target, part) => this.#dropOn(dragged, target, part),
      move: (id, place) => {
        this.#run({ type: 'move', id, ...place });
      },
    });
    onMenuClick(this.#more, (anchor) => {
      const first = this.#firstHidden();
      if (first !== null) this.#openMenu({ type: 'rest', first }, anchor);
    });
    this.#element.addEventListener('keydown', (event) => {
      this.#moveFocus(event);
    });
    new ResizeObserver(() => {
      this.#fit();
    }).observe(this.#element);
  }

  render({ appearance, bookmarkBar }: BrowserState, event: UiEvent): void {
    this.#element.hidden = !appearance.layout.bookmarkBar;
    if (event.type === 'menuShown') {
      this.#topic = event.menu?.type === 'bookmarks' ? event.menu.topic : null;
    } else if (bookmarkBar === this.#bar && event.type !== 'appearanceChanged') return;
    if (bookmarkBar !== this.#bar) this.#show(bookmarkBar);
    const hint = this.#items.querySelector('p');
    if (hint) setText(hint, texts().noBarBookmarks);
    this.#showOpen();
    this.#fit();
  }

  #show(bar: Bar): void {
    this.#bar = bar;
    this.#tree = new BookmarkTree(bar.list);
    const focused = document.activeElement?.getAttribute('data-id');
    const { entries } = bar.list;
    const buttons = entries.map((entry) => this.#createItem(entry));
    // An empty row would look like a mistake.
    this.#items.replaceChildren(...(buttons.length > 0 ? buttons : [createHint()]));
    buttons.find((button) => button.dataset['id'] === focused)?.focus();
  }

  #createItem(entry: Bookmark): HTMLButtonElement {
    const { id, content } = entry;
    const button = document.createElement('button');
    const name = document.createElement('span');
    const icon = new SiteIcon();
    name.className = 'meow-label';
    button.type = 'button';
    button.className = 'meow-bookmark';
    button.dataset['id'] = String(id);
    button.title = nameOf(entry);
    icon.render(this.#tree.iconOf(entry), content.type === 'folder' ? 'folder' : 'globe');
    setText(name, nameOf(entry));
    button.append(icon.element, name);
    button.addEventListener('contextmenu', (event) => {
      event.preventDefault();
      this.#openMenu({ type: 'actions', id }, pointOf(event));
    });
    if (content.type === 'folder') {
      button.ariaHasPopup = 'dialog';
      onMenuClick(button, (anchor) => {
        this.#openMenu({ type: 'folder', id }, anchor);
      });
      return button;
    }
    button.title += `\n${content.url}`;
    button.addEventListener('click', ({ ctrlKey, metaKey }) => {
      this.#run({ type: 'open', id, newTab: ctrlKey || metaKey });
    });
    button.addEventListener('auxclick', (event) => {
      if (event.button === 1) this.#run({ type: 'open', id, newTab: true });
    });
    return button;
  }

  /** Items without room wrap into a line nobody sees. The button at the end leads to them. */
  #fit(): void {
    if (this.#element.hidden) return;
    const buttons = this.#buttons();
    const isCut = (button: HTMLElement) => button.offsetTop > (buttons[0]?.offsetTop ?? 0);
    this.#more.hidden = !this.#bar?.next;
    // The button takes room itself.
    if (this.#more.hidden) this.#more.hidden = !buttons.some(isCut);
    const cut = buttons.map(isCut);
    buttons.forEach((button, index) => {
      button.inert = cut[index] ?? false;
    });
    this.#setStop(this.#stops().find(({ tabIndex }) => tabIndex === 0));
  }

  /** The first bookmark that is only in the menu at the end of the bar. */
  #firstHidden(): BookmarkId | null {
    const button = this.#buttons().find(({ inert }) => inert);
    return button ? idOf(button) : (this.#bar?.next ?? null);
  }

  #dropOn(dragged: BookmarkId, target: BookmarkId, part: number): Drop | null {
    if (!this.#bar) return null;
    const { list, next } = this.#bar;
    const rows = this.#tree.rows(list.entries, new Set());
    const row = rows.findIndex(({ entry }) => entry.id === target);
    const drop = dropOn(rows, row, part, next);
    return drop && canMove(this.#tree, dragged, drop.place) ? drop : null;
  }

  #showOpen(): void {
    const topic = this.#topic;
    for (const button of this.#buttons()) {
      const isOpen = topic?.type === 'folder' && topic.id === idOf(button);
      button.toggleAttribute('data-open', isOpen);
    }
    this.#more.toggleAttribute('data-open', topic?.type === 'rest');
  }

  /** The Tab key stops once in the bar, and the arrow keys move within it. */
  #moveFocus(event: KeyboardEvent): void {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const stops = this.#stops();
    const index = stops.findIndex((button) => button === document.activeElement);
    const isForward = getComputedStyle(this.#items).direction === 'ltr';
    const step = { ArrowRight: isForward ? 1 : -1, ArrowLeft: isForward ? -1 : 1 }[event.key];
    const target =
      step === undefined
        ? { Home: stops[0], End: stops.at(-1) }[event.key]
        : stops.at((index + step) % stops.length);
    if (!target) return;
    event.preventDefault();
    this.#setStop(target);
    target.focus();
  }

  #setStop(stop: HTMLElement | undefined): void {
    const stops = this.#stops();
    const chosen = stop ?? stops[0];
    for (const button of [...this.#buttons(), this.#more]) {
      setAttribute(button, 'tabindex', button === chosen ? '0' : '-1');
    }
  }

  #stops(): HTMLButtonElement[] {
    return [...this.#buttons(), this.#more].filter(({ hidden, inert }) => !hidden && !inert);
  }

  #buttons(): HTMLButtonElement[] {
    return [...this.#items.querySelectorAll('button')];
  }

  #openMenu(topic: BookmarkMenuTopic, anchor: Anchor): void {
    this.#run({ type: 'openMenu', topic, anchor });
  }

  #run(command: BookmarkCommand): void {
    this.#send({ type: 'bookmarks', command });
  }
}

function createHint(): HTMLElement {
  const hint = document.createElement('p');
  hint.className = 'meow-label';
  return hint;
}
